/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection tests.
//!
//! Preferences are global to the process, so everything runs in one test with
//! one `Servo` and switches modes with `Servo::set_preference`.
mod common;

use std::collections::HashMap;
use std::rc::Rc;

use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use satellite::net::test_util::{Server, make_body, make_server, replace_host_table};
use satellite::{JSValue, LoadStatus, PrefValue, Preferences, WebView, WebViewBuilder};
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

/// Helpers installed in each page. Each draws a fresh canvas, so results do
/// not depend on earlier calls.
const HELPERS: &str = r##"
window.fp = {
  hash(bytes) {
    let h = 2166136261;
    for (const b of bytes) { h ^= b; h = Math.imul(h, 16777619) >>> 0; }
    return h;
  },
  draw() {
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 32;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#f60";
    ctx.fillRect(2, 2, 40, 20);
    ctx.fillStyle = "rgba(0, 102, 153, 0.7)";
    ctx.font = "14px sans-serif";
    ctx.fillText("Satellite fp", 4, 20);
    ctx.beginPath();
    ctx.arc(48, 16, 10, 0, Math.PI * 2);
    ctx.fill();
    return ctx;
  },
  dataUrl() { return fp.draw().canvas.toDataURL(); },
  blankDataUrl() {
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 32;
    canvas.getContext("2d");
    return canvas.toDataURL();
  },
  imageHash() { return fp.hash(fp.draw().getImageData(0, 0, 64, 32).data); },
  // toDataURL of a WebGL 2 canvas while a pixel pack buffer is bound.
  dataUrlWithPackBuffer() {
    const gl = fp.gl("webgl2");
    const before = gl.canvas.toDataURL();
    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer);
    gl.bufferData(gl.PIXEL_PACK_BUFFER, 16 * 16 * 4, gl.STREAM_READ);
    return gl.canvas.toDataURL() === before && gl.getError() === 0;
  },
  imageAllZero() { return fp.draw().getImageData(0, 0, 64, 32).data.every(v => v === 0); },
  subRectsMatchFullRead() {
    const ctx = fp.draw();
    const full = ctx.getImageData(0, 0, 64, 32).data;
    for (let y = 0; y < 32; y += 3) {
      for (let x = 0; x < 64; x += 3) {
        const pixel = ctx.getImageData(x, y, 1, 1).data;
        const offset = (y * 64 + x) * 4;
        for (let i = 0; i < 4; i++) {
          if (pixel[i] !== full[offset + i]) return false;
        }
      }
    }
    return true;
  },
  // Writes the same varied, opaque pattern at two places in a canvas and
  // compares what reading each back gives.
  shiftedMatches() {
    const canvas = document.createElement("canvas");
    canvas.width = 160;
    canvas.height = 80;
    const ctx = canvas.getContext("2d");
    const pattern = ctx.createImageData(64, 32);
    for (let i = 0; i < 64 * 32; i++) {
      pattern.data.set([i % 251, (i * 7) % 241, (i * 13) % 239, 255], i * 4);
    }
    ctx.putImageData(pattern, 0, 0);
    ctx.putImageData(pattern, 77, 41);
    const a = ctx.getImageData(0, 0, 64, 32).data;
    const b = ctx.getImageData(77, 41, 64, 32).data;
    return a.every((v, i) => v === b[i]);
  },
  textWidth() { return fp.draw().measureText("Satellite fingerprinting").width; },
  // The font bounding box is the font's, whatever the text; the actual one
  // is the text's ink.
  fontBoxIgnoresText() {
    const ctx = document.createElement("canvas").getContext("2d");
    ctx.font = "48px sans-serif";
    const x = ctx.measureText("x");
    const tall = ctx.measureText("Hd");
    return x.fontBoundingBoxAscent === tall.fontBoundingBoxAscent &&
      x.fontBoundingBoxDescent === tall.fontBoundingBoxDescent &&
      x.actualBoundingBoxAscent < tall.actualBoundingBoxAscent &&
      x.actualBoundingBoxAscent < x.fontBoundingBoxAscent &&
      // The em square is the font size high, and split at the baseline as
      // the font box is. The two are the same height in some fonts, such as
      // Helvetica, the default on macOS.
      Math.abs(x.emHeightAscent + x.emHeightDescent - 48) < 1e-9 &&
      Math.abs(x.emHeightAscent * x.fontBoundingBoxDescent -
        x.emHeightDescent * x.fontBoundingBoxAscent) < 1e-6;
  },
  // With right-to-left text, "start" is the right edge, as when drawing.
  rtlStartIsRight() {
    const ctx = document.createElement("canvas").getContext("2d");
    ctx.font = "48px sans-serif";
    ctx.direction = "rtl";
    ctx.textAlign = "start";
    const m = ctx.measureText("abc");
    return m.actualBoundingBoxLeft > m.width / 2 && m.actualBoundingBoxRight < m.width / 2;
  },
  // With the default direction, "inherit", a right-to-left canvas element
  // measures right-to-left text too.
  inheritedRtlStartIsRight() {
    const canvas = document.createElement("canvas");
    canvas.dir = "rtl";
    const ctx = canvas.getContext("2d");
    ctx.font = "48px sans-serif";
    ctx.textAlign = "start";
    const m = ctx.measureText("abc");
    return m.actualBoundingBoxLeft > m.width / 2 && m.actualBoundingBoxRight < m.width / 2;
  },
  // readPixels into a pack buffer offset with none bound is an
  // INVALID_OPERATION, whatever the read framebuffer.
  readPixelsOffsetWithoutPackBuffer() {
    const gl = document.createElement("canvas").getContext("webgl2");
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    gl.getError();
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, 0);
    return gl.getError() === gl.INVALID_OPERATION;
  },
  // Copying from a framebuffer whose read buffer is NONE is an error.
  copyFromReadBufferNoneFails() {
    const gl = document.createElement("canvas").getContext("webgl2");
    const source = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, source);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, source, 0);
    gl.readBuffer(gl.NONE);
    const target = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, target);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.getError();
    gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 0, 0, 4, 4);
    return gl.getError() === gl.INVALID_OPERATION;
  },
  // A default framebuffer draw buffer of NONE still applies after a resize,
  // and only to the default framebuffer, even with one of the page's bound
  // during the resize.
  drawBufferNoneSurvivesResize() {
    const canvas = document.createElement("canvas");
    canvas.width = 8;
    canvas.height = 8;
    const gl = canvas.getContext("webgl2");
    gl.drawBuffers([gl.NONE]);
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    canvas.width = 16;
    gl.clearColor(1, 0, 0, 1);
    // The page's framebuffer still draws.
    gl.clear(gl.COLOR_BUFFER_BIT);
    const own = new Uint8Array(4 * 4 * 4);
    gl.readPixels(0, 0, 4, 4, gl.RGBA, gl.UNSIGNED_BYTE, own);
    // The default one still does not.
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.clear(gl.COLOR_BUFFER_BIT);
    const pixels = new Uint8Array(16 * 8 * 4);
    gl.readPixels(0, 0, 16, 8, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return own[0] === 255 && pixels.every(v => v === 0);
  },
  // One face's font ascent at many sizes, as a page would measure it to
  // average the noise away.
  ascents() {
    const ctx = document.createElement("canvas").getContext("2d");
    const ascents = [];
    for (let size = 48; size <= 120; size += 4) {
      ctx.font = `${size}px sans-serif`;
      ascents.push(ctx.measureText("x").fontBoundingBoxAscent);
    }
    return ascents.join(" ");
  },
  // Ratios of one string's metrics measured against two anchors: dividing
  // them would cancel a factor applied after the anchor.
  anchorRatios() {
    const ctx = fp.draw();
    const measure = (align, baseline) => {
      ctx.textAlign = align;
      ctx.textBaseline = baseline;
      return ctx.measureText("Satellite fingerprinting");
    };
    const a = measure("left", "alphabetic");
    const b = measure("right", "bottom");
    return `${a.actualBoundingBoxRight / b.actualBoundingBoxRight} ` +
      `${a.fontBoundingBoxAscent / b.fontBoundingBoxAscent}`;
  },
  gl(type) {
    const canvas = document.createElement("canvas");
    canvas.width = 16;
    canvas.height = 16;
    const gl = canvas.getContext(type);
    // Noise depends on pixel values, so give every pixel its own colour.
    gl.enable(gl.SCISSOR_TEST);
    for (let y = 0; y < 16; y++) {
      for (let x = 0; x < 16; x++) {
        gl.scissor(x, y, 1, 1);
        gl.clearColor(x / 15, y / 15, ((x * 7 + y * 3) % 16) / 15, 1.0);
        gl.clear(gl.COLOR_BUFFER_BIT);
      }
    }
    gl.disable(gl.SCISSOR_TEST);
    return gl;
  },
  readPixels(type) {
    const gl = fp.gl(type);
    const pixels = new Uint8Array(16 * 16 * 4);
    gl.readPixels(0, 0, 16, 16, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return pixels;
  },
  readPixelsHash(type) { return fp.hash(fp.readPixels(type)); },
  readPixelsAllZero(type) { return fp.readPixels(type).every(v => v === 0); },
  // Reads the same pixels directly and through a pixel pack buffer.
  packBufferMatchesDirectRead() {
    const gl = fp.gl("webgl2");
    const direct = new Uint8Array(16 * 16 * 4);
    gl.readPixels(0, 0, 16, 16, gl.RGBA, gl.UNSIGNED_BYTE, direct);
    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer);
    gl.bufferData(gl.PIXEL_PACK_BUFFER, direct.length, gl.STREAM_READ);
    gl.readPixels(0, 0, 16, 16, gl.RGBA, gl.UNSIGNED_BYTE, 0);
    const packed = new Uint8Array(direct.length);
    gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, packed);
    return direct.every((v, i) => v === packed[i]);
  },
  unmaskedRenderer() {
    const gl = fp.gl("webgl");
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "no extension";
  },
  // Captures shader output with transform feedback and reads it back, directly
  // and after copying it into another buffer.
  transformFeedback() {
    const gl = fp.gl("webgl2");
    // Reports the first call that raised a GL error.
    const check = step => {
      const error = gl.getError();
      if (error) throw new Error(`${step}: GL error ${error}`);
    };
    try {
      const shader = (type, source) => {
        const s = gl.createShader(type);
        gl.shaderSource(s, source);
        gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
          throw new Error("compile failed: " + gl.getShaderInfoLog(s));
        }
        return s;
      };
      const program = gl.createProgram();
      gl.attachShader(program, shader(gl.VERTEX_SHADER, `#version 300 es
        out float v;
        void main() {
          v = sin(float(gl_VertexID) * 1.7) * 0.123456 + 1.0;
          gl_Position = vec4(0.0);
        }`));
      gl.attachShader(program, shader(gl.FRAGMENT_SHADER, `#version 300 es
        precision mediump float;
        out vec4 c;
        void main() { c = vec4(1.0); }`));
      gl.transformFeedbackVaryings(program, ["v"], gl.SEPARATE_ATTRIBS);
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
        throw new Error("link failed: " + gl.getProgramInfoLog(program));
      }
      gl.useProgram(program);
      check("program");
      const count = 1024;
      // Capture through the default transform feedback object, after binding
      // and unbinding another, which reports as null.
      gl.bindTransformFeedback(gl.TRANSFORM_FEEDBACK, gl.createTransformFeedback());
      gl.bindTransformFeedback(gl.TRANSFORM_FEEDBACK, null);
      if (gl.getParameter(gl.TRANSFORM_FEEDBACK_BINDING) !== null) {
        throw new Error("default transform feedback binding is not null");
      }
      const captured = gl.createBuffer();
      gl.bindBuffer(gl.TRANSFORM_FEEDBACK_BUFFER, captured);
      gl.bufferData(gl.TRANSFORM_FEEDBACK_BUFFER, count * 4, gl.STREAM_READ);
      gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER, 0, captured);
      check("bind feedback buffer");
      gl.enable(gl.RASTERIZER_DISCARD);
      gl.beginTransformFeedback(gl.POINTS);
      check("beginTransformFeedback");
      gl.drawArrays(gl.POINTS, 0, count);
      check("drawArrays");
      gl.endTransformFeedback();
      gl.disable(gl.RASTERIZER_DISCARD);
      gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER, 0, null);
      check("endTransformFeedback");

      const direct = new Uint8Array(count * 4);
      gl.bindBuffer(gl.COPY_READ_BUFFER, captured);
      gl.getBufferSubData(gl.COPY_READ_BUFFER, 0, direct);
      check("getBufferSubData");

      const copy = gl.createBuffer();
      gl.bindBuffer(gl.COPY_WRITE_BUFFER, copy);
      gl.bufferData(gl.COPY_WRITE_BUFFER, count * 4, gl.STREAM_READ);
      gl.copyBufferSubData(gl.COPY_READ_BUFFER, gl.COPY_WRITE_BUFFER, 0, 0, count * 4);
      check("copyBufferSubData");
      const copied = new Uint8Array(count * 4);
      gl.getBufferSubData(gl.COPY_WRITE_BUFFER, 0, copied);
      check("getBufferSubData of the copy");
      return {
        hash: fp.hash(direct),
        allZero: direct.every(v => v === 0),
        copyMatches: direct.every((v, i) => v === copied[i]),
      };
    } catch (error) {
      return String(error);
    }
  },
  // Data the page uploaded itself and never ran through the GPU.
  plainBufferUntouched() {
    const gl = fp.gl("webgl2");
    const data = new Float32Array(1024).map((_, i) => 1 + i * 0.37);
    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.COPY_READ_BUFFER, buffer);
    gl.bufferData(gl.COPY_READ_BUFFER, data, gl.STATIC_READ);
    const out = new Float32Array(1024);
    gl.getBufferSubData(gl.COPY_READ_BUFFER, 0, out);
    return out.every((v, i) => v === data[i]);
  },
  textWidthIn(family) {
    const ctx = document.createElement("canvas").getContext("2d");
    ctx.font = `32px ${family}`;
    return ctx.measureText("mmmmmmmmmmlli WWW 0123456789").width;
  },
  // The alpha that readPixels gives for the -Z face of an RGB cube map,
  // whose +X face has no image.
  cubeFaceReadAlpha() {
    const gl = document.createElement("canvas").getContext("webgl2");
    const cube = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_CUBE_MAP, cube);
    gl.texImage2D(gl.TEXTURE_CUBE_MAP_NEGATIVE_Z, 0, gl.RGB8, 4, 4, 0, gl.RGB, gl.UNSIGNED_BYTE, null);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_CUBE_MAP_NEGATIVE_Z, cube, 0);
    const pixels = new Uint8Array(4 * 4 * 4);
    gl.readPixels(0, 0, 4, 4, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return pixels[3];
  },
  // Whether text filled with a pattern that repeats along `repeat`'s axis
  // only, away from the origin, has ink above its baseline: the fill is
  // bounded by the text's bounds along that axis.
  patternTextInkAboveBaseline(repeat) {
    const source = document.createElement("canvas");
    source.width = repeat === "repeat-x" ? 8 : 100;
    source.height = repeat === "repeat-x" ? 100 : 8;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#f00";
    sourceCtx.fillRect(0, 0, source.width, source.height);
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = ctx.createPattern(source, repeat);
    ctx.font = "40px sans-serif";
    ctx.fillText("H", 50, 60);
    const pixels = ctx.getImageData(50, 0, 50, 58).data;
    for (let i = 0; i < pixels.length; i += 4) {
      if (pixels[i] > 0) {
        return true;
      }
    }
    return false;
  },
  // A stroke with a pattern that repeats along x only draws the outer half
  // of its left edge, outside the rectangle it strokes.
  patternStrokeOuterEdge() {
    const source = document.createElement("canvas");
    source.width = 8;
    source.height = 200;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#f00";
    sourceCtx.fillRect(0, 0, 8, 200);
    const canvas = document.createElement("canvas");
    canvas.width = 150;
    canvas.height = 150;
    const ctx = canvas.getContext("2d");
    ctx.strokeStyle = ctx.createPattern(source, "repeat-x");
    ctx.lineWidth = 20;
    ctx.strokeRect(20, 20, 100, 100);
    return ctx.getImageData(12, 60, 1, 1).data[0] === 255;
  },
  // A pattern that repeats along x, drawn under a scale and rotated: drawn
  // along its strip only.
  scaledAndRotatedPatterns() {
    const source = document.createElement("canvas");
    source.width = 10;
    source.height = 20;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#f00";
    sourceCtx.fillRect(0, 0, 10, 20);
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    ctx.save();
    ctx.scale(2, 2);
    ctx.fillStyle = ctx.createPattern(source, "repeat-x");
    ctx.fillRect(0, 0, 10, 10);
    ctx.restore();
    const scaled = ctx.getImageData(15, 15, 1, 1).data[0] === 255;
    ctx.clearRect(0, 0, 100, 100);
    const pattern = ctx.createPattern(source, "repeat-x");
    pattern.setTransform(new DOMMatrix().translate(50, 50).rotate(30));
    ctx.fillStyle = pattern;
    ctx.fillRect(0, 0, 100, 100);
    const inStrip = ctx.getImageData(45, 58, 1, 1).data[0] === 255;
    const outsideStrip = ctx.getImageData(10, 90, 1, 1).data[3] === 0;
    return [scaled, inStrip, outsideStrip].join(",");
  },
  // Filling with a pattern that does not repeat under "copy" clears the
  // canvas outside the pattern, where it is transparent.
  copyPatternClearsOutside() {
    const source = document.createElement("canvas");
    source.width = 10;
    source.height = 10;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#0f0";
    sourceCtx.fillRect(0, 0, 10, 10);
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#f00";
    ctx.fillRect(0, 0, 100, 100);
    ctx.globalCompositeOperation = "copy";
    ctx.fillStyle = ctx.createPattern(source, "no-repeat");
    ctx.fillRect(0, 0, 50, 50);
    const at = (x, y) => Array.from(ctx.getImageData(x, y, 1, 1).data.slice(0, 4)).join(",");
    const result = [at(5, 5), at(30, 30), at(80, 80)];
    // A pattern squashed flat is transparent everywhere.
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = "#f00";
    ctx.fillRect(0, 0, 100, 100);
    ctx.globalCompositeOperation = "copy";
    const flat = ctx.createPattern(source, "no-repeat");
    flat.setTransform({ a: 0, b: 0, c: 0, d: 0, e: 0, f: 0 });
    ctx.fillStyle = flat;
    ctx.fillRect(0, 0, 50, 50);
    result.push(at(5, 5), at(80, 80));
    return result.join(";");
  },
  // Under "copy", a pixel half covered by a pattern's edge holds half the
  // pattern and none of the old canvas, and a translucent pattern replaces
  // the canvas where it is drawn and clears the rest, inside its rectangle
  // too.
  copyPatternEdgesAndInside() {
    const source = (size, colour) => {
      const canvas = document.createElement("canvas");
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = colour;
      ctx.fillRect(0, 0, size, size);
      return canvas;
    };
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    const at = (x, y) => Array.from(ctx.getImageData(x, y, 1, 1).data.slice(0, 4));
    ctx.fillStyle = "#f00";
    ctx.fillRect(0, 0, 100, 100);
    ctx.globalCompositeOperation = "copy";
    const moved = ctx.createPattern(source(20, "#0f0"), "no-repeat");
    moved.setTransform(new DOMMatrix().translate(10.5, 10.5));
    ctx.fillStyle = moved;
    ctx.fillRect(0, 0, 100, 100);
    const edge = at(10, 20);
    const edgeOk = edge[0] < 20 && edge[3] > 100 && edge[3] < 160;
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = "#f00";
    ctx.fillRect(0, 0, 100, 100);
    ctx.globalCompositeOperation = "copy";
    ctx.fillStyle = ctx.createPattern(source(100, "rgba(0, 255, 0, 0.5)"), "no-repeat");
    ctx.fillRect(10, 10, 5, 5);
    const drawn = at(12, 12);
    const drawnOk = drawn[0] === 0 && drawn[1] === 255 && Math.abs(drawn[3] - 128) <= 1;
    const insideOk = at(50, 50)[3] === 0;
    return [edgeOk, drawnOk, insideOk].join(",");
  },
  // A pattern with the transform that scales x by 1 / `scale` and y by
  // `scale`, filling the canvas.
  extremePatternTransform(repetition, scale) {
    const source = document.createElement("canvas");
    source.width = 10;
    source.height = 10;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#0f0";
    sourceCtx.fillRect(0, 0, 10, 10);
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    const pattern = ctx.createPattern(source, repetition);
    pattern.setTransform({ a: 1 / scale, d: scale });
    ctx.fillStyle = pattern;
    ctx.fillRect(0, 0, 100, 100);
    return Array.from(ctx.getImageData(50, 50, 1, 1).data).join(",");
  },
  // Transform feedback buffer bindings belong to each transform feedback
  // object, so binding another shows its own.
  transformFeedbackBindingsPerObject() {
    const gl = document.createElement("canvas").getContext("webgl2");
    const buffer = gl.createBuffer();
    gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER, 0, buffer);
    const other = gl.createTransformFeedback();
    gl.bindTransformFeedback(gl.TRANSFORM_FEEDBACK, other);
    const onOther = gl.getIndexedParameter(gl.TRANSFORM_FEEDBACK_BUFFER_BINDING, 0);
    gl.bindTransformFeedback(gl.TRANSFORM_FEEDBACK, null);
    const onDefault = gl.getIndexedParameter(gl.TRANSFORM_FEEDBACK_BUFFER_BINDING, 0);
    const noError = gl.getError() === gl.NO_ERROR;
    // Not while it captures.
    const program = gl.createProgram();
    const shader = (type, source) => {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    };
    shader(gl.VERTEX_SHADER, "#version 300 es\nout float v; void main() { v = 1.0; gl_Position = vec4(0.0); }");
    shader(gl.FRAGMENT_SHADER, "#version 300 es\nprecision mediump float; out vec4 c; void main() { c = vec4(1.0); }");
    gl.transformFeedbackVaryings(program, ["v"], gl.SEPARATE_ATTRIBS);
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.bindBuffer(gl.TRANSFORM_FEEDBACK_BUFFER, buffer);
    gl.bufferData(gl.TRANSFORM_FEEDBACK_BUFFER, 64, gl.STATIC_DRAW);
    gl.beginTransformFeedback(gl.POINTS);
    gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER, 0, gl.createBuffer());
    const rejected = gl.getError() === gl.INVALID_OPERATION;
    gl.endTransformFeedback();
    return [onOther === null, onDefault === buffer, noError, rejected].join(",");
  },
  // Rectangles drawn with a shadow are drawn themselves.
  shadowedRectsDraw() {
    const canvas = document.createElement("canvas");
    canvas.width = 100;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    ctx.shadowColor = "black";
    ctx.shadowBlur = 4;
    ctx.fillStyle = "#0f0";
    ctx.fillRect(0, 0, 50, 50);
    ctx.strokeStyle = "#00f";
    ctx.lineWidth = 6;
    ctx.strokeRect(60, 60, 30, 30);
    // One far larger than the canvas, or than a draw target can be.
    ctx.fillStyle = "#f0f";
    ctx.fillRect(0, 95, 70000, 5);
    // Ones off the canvas whose shadow an offset brings onto it, and a
    // blur far wider than any canvas.
    ctx.shadowOffsetX = 100;
    ctx.fillRect(-100, 10, 100, 10);
    ctx.shadowOffsetX = 0;
    ctx.shadowBlur = 1e9;
    ctx.fillRect(-70000, 0, 140000, 1);
    // An image drawn with a shadow is drawn too.
    const image = document.createElement("canvas");
    image.width = 10;
    image.height = 10;
    const imageCtx = image.getContext("2d");
    imageCtx.fillStyle = "#ff0";
    imageCtx.fillRect(0, 0, 10, 10);
    ctx.shadowBlur = 4;
    ctx.drawImage(image, 30, 60);
    const at = (x, y) => Array.from(ctx.getImageData(x, y, 1, 1).data.slice(0, 4)).join(",");
    return [at(10, 10), at(60, 75), at(99, 97), at(35, 65)].join(";");
  },
  // A pattern that does not repeat is drawn where its own transform puts
  // it.
  transformedPatternShows() {
    // Red in its top left quarter and green elsewhere, so that the
    // image itself tells apart from its edges stretched outwards.
    const source = document.createElement("canvas");
    source.width = 50;
    source.height = 50;
    const sourceCtx = source.getContext("2d");
    sourceCtx.fillStyle = "#0f0";
    sourceCtx.fillRect(0, 0, 50, 50);
    sourceCtx.fillStyle = "#f00";
    sourceCtx.fillRect(0, 0, 25, 25);
    const canvas = document.createElement("canvas");
    canvas.width = 200;
    canvas.height = 200;
    const ctx = canvas.getContext("2d");
    const pattern = ctx.createPattern(source, "no-repeat");
    pattern.setTransform(new DOMMatrix().translate(100, 100));
    ctx.fillStyle = pattern;
    ctx.fillRect(0, 0, 200, 200);
    const at = (x, y) => Array.from(ctx.getImageData(x, y, 1, 1).data.slice(0, 4));
    const same = (a, b) => a.every((v, i) => v === b[i]);
    return same(at(110, 110), [255, 0, 0, 255]) &&
      same(at(140, 140), [0, 255, 0, 255]) &&
      at(20, 20)[3] === 0;
  },
  // Starting to draw to a framebuffer object clears only its attachments
  // that hold no content yet, not one drawn to through another.
  firstDrawKeepsDrawnAttachment() {
    const gl = document.createElement("canvas").getContext("webgl2");
    // Renderbuffers, which start uninitialized, unlike textures.
    const renderbuffer = () => {
      const r = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, r);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 4, 4);
      return r;
    };
    const drawn = renderbuffer();
    const first = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, first);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, drawn);
    gl.clearColor(1, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    const second = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, second);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, renderbuffer());
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.RENDERBUFFER, drawn);
    gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.NONE]);
    gl.clearColor(0, 1, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bindFramebuffer(gl.FRAMEBUFFER, first);
    const pixels = new Uint8Array(4 * 4 * 4);
    gl.readPixels(0, 0, 4, 4, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return pixels[0] === 255 && pixels[1] === 0 && pixels[3] === 255;
  },
  // Reading a framebuffer object whose draw buffers leave out the read
  // attachment, after its storage was replaced, reads zeroes.
  uninitializedReadAttachmentIsZero() {
    const gl = document.createElement("canvas").getContext("webgl2");
    const renderbuffer = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, renderbuffer);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 16, 16);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, renderbuffer);
    gl.clearColor(1, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 16, 16);
    gl.drawBuffers([gl.NONE]);
    const pixels = new Uint8Array(16 * 16 * 4);
    gl.readPixels(0, 0, 16, 16, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    return gl.getError() === gl.NO_ERROR && pixels.every(v => v === 0);
  },
  // Declares a face for `family` from the installed font `source`, which
  // loads once text uses it.
  addLocalFace(family, source) {
    const style = document.createElement("style");
    style.id = "local-face";
    style.textContent =
      `@font-face { font-family: "${family}"; src: local("${source}"); }`;
    document.head.appendChild(style);
    return true;
  },
  // Declares a family that is not installed, with a regular face from the
  // installed font `regular` and a bold one from `bold`.
  addTwoFaceFamily(regular, bold) {
    const style = document.createElement("style");
    style.id = "two-face-family";
    style.textContent = `
      @font-face { font-family: "Two Face Test"; font-weight: 400; src: local("${regular}"); }
      @font-face { font-family: "Two Face Test"; font-weight: 700; src: local("${bold}"); }`;
    document.head.appendChild(style);
    return true;
  },
  boldTextWidthIn(family) {
    const ctx = document.createElement("canvas").getContext("2d");
    ctx.font = `bold 32px ${family}`;
    return ctx.measureText("mmmmmmmmmmlli WWW 0123456789").width;
  },
  removeTwoFaceFamily() {
    document.getElementById("two-face-family").remove();
    return true;
  },
  removeLocalFace() {
    document.getElementById("local-face").remove();
    return true;
  },
  // Text metrics of the default baseline, then with `top` and `bottom`.
  emHeightsAtEdges() {
    const ctx = document.createElement("canvas").getContext("2d");
    ctx.font = "40px sans-serif";
    ctx.textBaseline = "top";
    const top = ctx.measureText("A");
    ctx.textBaseline = "bottom";
    const bottom = ctx.measureText("A");
    return Math.abs(top.emHeightAscent) < 1e-9 &&
      Math.abs(bottom.emHeightDescent) < 1e-9 &&
      Math.abs(top.emHeightDescent - 40) < 1e-9 &&
      Math.abs(bottom.emHeightAscent - 40) < 1e-9;
  },
  async webgpuReadback() {
    if (!navigator.gpu) return "no navigator.gpu";
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) return "no adapter";
    const device = await adapter.requestDevice();
    const size = 4096;
    const data = new Float32Array(size / 4).map((_, i) => 1 + i * 0.37);
    const readThrough = async (usage) => {
      const source = device.createBuffer({ size, usage: usage | GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(source, 0, data);
      const read = device.createBuffer({ size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
      const encoder = device.createCommandEncoder();
      encoder.copyBufferToBuffer(source, 0, read, 0, size);
      device.queue.submit([encoder.finish()]);
      await read.mapAsync(GPUMapMode.READ);
      const bytes = new Uint8Array(read.getMappedRange().slice(0));
      read.unmap();
      return bytes;
    };
    // A storage buffer may hold shader output, so reads of it are protected.
    const storage = await readThrough(GPUBufferUsage.STORAGE);
    // A buffer that only ever held the page's own data is returned unchanged.
    const plain = await readThrough(0);
    // A copy encoded before its source receives shader-writable data, but
    // submitted after it.
    const middle = device.createBuffer({ size, usage: GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
    const late = device.createBuffer({ size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
    const second = device.createCommandEncoder();
    second.copyBufferToBuffer(middle, 0, late, 0, size);
    const storageSource = device.createBuffer({ size, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(storageSource, 0, data);
    const first = device.createCommandEncoder();
    first.copyBufferToBuffer(storageSource, 0, middle, 0, size);
    device.queue.submit([first.finish(), second.finish()]);
    await late.mapAsync(GPUMapMode.READ);
    const reordered = new Uint8Array(late.getMappedRange().slice(0));
    late.unmap();
    // One encoder copying between the same pair of buffers before and after
    // the first of them receives shader-writable data.
    const hop = device.createBuffer({ size, usage: GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
    const end = device.createBuffer({ size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
    const repeat = device.createCommandEncoder();
    repeat.copyBufferToBuffer(hop, 0, end, 0, size);
    repeat.copyBufferToBuffer(storageSource, 0, hop, 0, size);
    repeat.copyBufferToBuffer(hop, 0, end, 0, size);
    device.queue.submit([repeat.finish()]);
    await end.mapAsync(GPUMapMode.READ);
    const repeated = new Uint8Array(end.getMappedRange().slice(0));
    end.unmap();
    const original = new Uint8Array(data.buffer);
    return {
      vendor: adapter.info.vendor,
      allZero: storage.every(v => v === 0),
      storageUnchanged: storage.every((v, i) => v === original[i]),
      reorderedUnchanged: reordered.every((v, i) => v === original[i]),
      reorderedAllZero: reordered.every(v => v === 0),
      repeatedUnchanged: repeated.every((v, i) => v === original[i]),
      repeatedAllZero: repeated.every(v => v === 0),
      plainUnchanged: plain.every((v, i) => v === original[i]),
    };
  },
  // A default framebuffer draw buffer of NONE still applies after frames
  // are presented, each of which swaps in another back buffer.
  startDrawBufferAcrossFrames() {
    window.drawBufferResult = undefined;
    const canvas = document.createElement("canvas");
    canvas.width = 8;
    canvas.height = 8;
    document.body.appendChild(canvas);
    const gl = canvas.getContext("webgl2");
    gl.drawBuffers([gl.NONE]);
    gl.clearColor(1, 0, 0, 1);
    // Then back to BACK: back buffers are reused, and every frame's clear
    // must draw again, whichever one is swapped in.
    let frames = 0;
    let ok = true;
    const pixels = new Uint8Array(8 * 8 * 4);
    const frame = () => {
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.readPixels(0, 0, 8, 8, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      if (frames < 4) {
        ok = ok && pixels.every(v => v === 0);
      } else {
        ok = ok && pixels[0] === 255 && pixels[3] === 255;
      }
      frames++;
      if (frames === 4) {
        gl.drawBuffers([gl.BACK]);
      }
      if (frames < 8) {
        requestAnimationFrame(frame);
        return;
      }
      window.drawBufferResult = ok;
      canvas.remove();
    };
    requestAnimationFrame(frame);
    return true;
  },
  startWebgpuReadback() {
    window.webgpuResult = undefined;
    fp.webgpuReadback().then(
      result => { window.webgpuResult = result; },
      error => { window.webgpuResult = "error: " + error; });
    return true;
  },
};
true
"##;

/// Serves a blank page on every host in `hosts`, which resolve to this machine.
/// Hosts under `localhost` are secure contexts, which WebGPU needs.
/// `getImageData` and `putImageData` with rectangles that the canvas edge or
/// the dirty rectangle clips must keep each pixel at its place.
const CLIPPED_IMAGE_DATA: &str = r##"
(() => {
  const canvas = document.createElement("canvas");
  canvas.width = 4;
  canvas.height = 2;
  const ctx = canvas.getContext("2d");
  const pixel = (x, y) => Array.from(ctx.getImageData(x, y, 1, 1).data).join();
  ctx.fillStyle = "#f00";
  ctx.fillRect(0, 0, 1, 1);
  ctx.fillStyle = "#0f0";
  ctx.fillRect(0, 1, 1, 1);
  // Past the left and top edges: canvas (0, 0) is at (1, 1) in the result.
  const read = ctx.getImageData(-1, -1, 3, 3).data;
  const at = (x, y) => Array.from(read.slice((y * 3 + x) * 4, (y * 3 + x) * 4 + 4)).join();
  if (at(0, 0) !== "0,0,0,0" || at(1, 1) !== "255,0,0,255" || at(1, 2) !== "0,255,0,255") {
    return `getImageData: ${Array.from(read).join()}`;
  }
  ctx.clearRect(0, 0, 4, 2);
  const image = new ImageData(new Uint8ClampedArray([
    255, 0, 0, 255,  0, 0, 255, 255,
  ]), 2, 1);
  // Past the left edge: image (1, 0) lands at canvas (0, 0).
  ctx.putImageData(image, -1, 0);
  if (pixel(0, 0) !== "0,0,255,255") {
    return `putImageData at -1: ${pixel(0, 0)}`;
  }
  // A dirty rectangle starting left of the image: image (0, 0) lands at
  // canvas (2, 1), not shifted by the clipped part.
  ctx.putImageData(image, 2, 1, -1, 0, 2, 1);
  if (pixel(2, 1) !== "255,0,0,255" || pixel(1, 1) !== "0,0,0,0") {
    return `putImageData dirty: ${pixel(1, 1)} ${pixel(2, 1)}`;
  }
  // Image data whose buffer is detached throws.
  const detached = new ImageData(1, 1);
  try {
    structuredClone(detached.data.buffer, { transfer: [detached.data.buffer] });
  } catch (e) {}
  if (detached.data.buffer.byteLength === 0) {
    try {
      ctx.putImageData(detached, 0, 0);
      return "putImageData of detached data did not throw";
    } catch (e) {
      if (e.name !== "InvalidStateError") {
        return `putImageData of detached data threw ${e.name}`;
      }
    }
  }
  return "ok";
})()
"##;

/// Reads with the most negative origins and sizes. Each may throw, but none
/// may crash.
const EXTREME_RECTANGLES: &str = r##"
(() => {
  const min = -2147483648;
  const ctx = document.createElement("canvas").getContext("2d");
  const attempts = [
    () => ctx.getImageData(min, min, 1, 1),
    () => ctx.getImageData(0, 0, min, 1),
    () => ctx.getImageData(0, 0, 1, min),
    () => ctx.putImageData(new ImageData(1, 1), 0, 0, 0, 0, min, min),
  ];
  for (const kind of ["webgl", "webgl2"]) {
    const gl = document.createElement("canvas").getContext(kind);
    attempts.push(() => gl.readPixels(min, min, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4)));
  }
  for (const attempt of attempts) {
    try { attempt(); } catch (e) {}
  }
  return "ok";
})()
"##;

fn serve(hosts: &[&str]) -> (Server, u16) {
    let ip = "127.0.0.1".parse().unwrap();
    replace_host_table(HashMap::from_iter(
        hosts.iter().map(|host| (host.to_string(), ip)),
    ));
    let handler = |_: HyperRequest<Incoming>,
                   response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
        *response.body_mut() = make_body(b"<!DOCTYPE html><title>fp</title>".to_vec());
    };
    let (server, url) = make_server(handler);
    let port = url.port().unwrap();
    (server, port)
}

/// Opens `http://{host}:{port}/` as a top-level page, with the helpers.
fn page(servo_test: &ServoTest, host: &str, port: u16) -> WebView {
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let url = format!("http://{host}:{port}/");
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse(&url).unwrap())
        .delegate(delegate)
        .build();
    servo_test.spin(|| webview.load_status() != LoadStatus::Complete);
    assert_eq!(
        evaluate_javascript(servo_test, webview.clone(), HELPERS),
        Ok(JSValue::Boolean(true)),
    );
    webview
}

fn eval(servo_test: &ServoTest, webview: &WebView, script: &str) -> JSValue {
    evaluate_javascript(servo_test, webview.clone(), script)
        .unwrap_or_else(|error| panic!("{script} failed: {error:?}"))
}

/// Runs `fp.webgpuReadback()` and waits for its result.
fn webgpu_readback(servo_test: &ServoTest, webview: &WebView) -> JSValue {
    assert_eq!(
        eval(servo_test, webview, "fp.startWebgpuReadback()"),
        JSValue::Boolean(true)
    );
    for _ in 0..10_000 {
        let result = eval(
            servo_test,
            webview,
            "window.webgpuResult === undefined ? null : window.webgpuResult",
        );
        if result != JSValue::Null {
            return result;
        }
    }
    panic!("WebGPU readback did not finish");
}

/// Runs `fp.startDrawBufferAcrossFrames()` and waits for its result.
fn draw_buffer_across_frames(servo_test: &ServoTest, webview: &WebView) -> JSValue {
    assert_eq!(
        eval(servo_test, webview, "fp.startDrawBufferAcrossFrames()"),
        JSValue::Boolean(true)
    );
    for _ in 0..10_000 {
        let result = eval(
            servo_test,
            webview,
            "window.drawBufferResult === undefined ? null : window.drawBufferResult",
        );
        if result != JSValue::Null {
            return result;
        }
    }
    panic!("The frames did not run");
}

fn object_field(value: &JSValue, field: &str) -> JSValue {
    let JSValue::Object(fields) = value else {
        panic!("expected an object, got {value:?}");
    };
    fields
        .get(field)
        .cloned()
        .unwrap_or_else(|| panic!("{field} missing from {value:?}"))
}

fn set_mode(servo_test: &ServoTest, mode: &str) {
    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str(mode.into()),
    );
}

#[test]
fn test_canvas_fingerprint_protection() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            dom_webgl2_enabled: true,
            dom_webgpu_enabled: true,
            ..Default::default()
        };
        builder.preferences(preferences)
    });
    // Two top-level sites. (A data: URL page would have an opaque origin,
    // which is new on every load, so protection blocks rather than noises it.)
    let (_server, port) = serve(&["a.localhost", "b.localhost"]);
    let site_a = page(&servo_test, "a.localhost", port);
    let site_b = page(&servo_test, "b.localhost", port);
    let eval_a = |script: &str| eval(&servo_test, &site_a, script);

    // Off: record what the page really draws.
    set_mode(&servo_test, "off");
    let clean_data_url = eval_a("fp.dataUrl()");
    let clean_image = eval_a("fp.imageHash()");
    let clean_width = eval_a("fp.textWidth()");
    let clean_anchor_ratios = eval_a("fp.anchorRatios()");
    let clean_ascents = eval_a("fp.ascents()");
    assert_eq!(eval_a("fp.fontBoxIgnoresText()"), JSValue::Boolean(true));
    assert_eq!(eval_a("fp.rtlStartIsRight()"), JSValue::Boolean(true));
    assert_eq!(eval_a("fp.emHeightsAtEdges()"), JSValue::Boolean(true));
    assert_eq!(
        eval_a("fp.patternTextInkAboveBaseline('repeat-x')"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.patternTextInkAboveBaseline('repeat-y')"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.uninitializedReadAttachmentIsZero()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.patternStrokeOuterEdge()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.transformedPatternShows()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.copyPatternClearsOutside()"),
        JSValue::String("0,255,0,255;0,0,0,0;0,0,0,0;0,0,0,0;0,0,0,0".into())
    );
    assert_eq!(
        eval_a("fp.copyPatternEdgesAndInside()"),
        JSValue::String("true,true,true".into())
    );
    assert_eq!(
        eval_a("fp.extremePatternTransform('repeat-x', 1e3)"),
        JSValue::String("0,255,0,255".into())
    );
    // Pattern transforms are kept as `f32`, so this one overflows: it paints
    // nothing, whether it repeats along both axes or not.
    for repetition in ["repeat-x", "repeat"] {
        assert_eq!(
            eval_a(&format!(
                "fp.extremePatternTransform('{repetition}', 1e305)"
            )),
            JSValue::String("0,0,0,0".into())
        );
    }
    assert_eq!(
        eval_a("fp.transformFeedbackBindingsPerObject()"),
        JSValue::String("true,true,true,true".into())
    );
    assert_eq!(
        eval_a("fp.shadowedRectsDraw()"),
        JSValue::String("0,255,0,255;0,0,255,255;255,0,255,255;255,255,0,255".into())
    );
    assert_eq!(
        eval_a("fp.scaledAndRotatedPatterns()"),
        JSValue::String("true,true,true".into())
    );
    assert_eq!(
        eval_a("fp.firstDrawKeepsDrawnAttachment()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.inheritedRtlStartIsRight()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.copyFromReadBufferNoneFails()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.readPixelsOffsetWithoutPackBuffer()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.drawBufferNoneSurvivesResize()"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        draw_buffer_across_frames(&servo_test, &site_a),
        JSValue::Boolean(true)
    );
    let clean_webgl = eval_a("fp.readPixelsHash('webgl')");
    let clean_webgl2 = eval_a("fp.readPixelsHash('webgl2')");
    assert_eq!(eval_a("fp.imageHash()"), clean_image);
    assert_eq!(eval_a("fp.shiftedMatches()"), JSValue::Boolean(true));
    assert_eq!(eval_a("fp.dataUrlWithPackBuffer()"), JSValue::Boolean(true));
    // The most negative origins and sizes must not overflow, which would crash
    // the content process in builds with overflow checks.
    assert_eq!(eval_a(EXTREME_RECTANGLES), JSValue::String("ok".into()),);
    assert_eq!(eval_a(CLIPPED_IMAGE_DATA), JSValue::String("ok".into()));
    let clean_feedback = eval_a("fp.transformFeedback()");
    assert!(
        matches!(clean_feedback, JSValue::Object(_)),
        "transform feedback failed: {clean_feedback:?}"
    );
    assert_eq!(
        object_field(&clean_feedback, "copyMatches"),
        JSValue::Boolean(true)
    );
    let clean_gpu = webgpu_readback(&servo_test, &site_a);
    let webgpu_available = matches!(clean_gpu, JSValue::Object(_));
    if webgpu_available {
        assert_eq!(
            object_field(&clean_gpu, "storageUnchanged"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&clean_gpu, "reorderedUnchanged"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&clean_gpu, "repeatedUnchanged"),
            JSValue::Boolean(true)
        );
    } else {
        eprintln!("Skipping the WebGPU checks: {clean_gpu:?}");
    }
    assert_ne!(
        eval_a("fp.unmaskedRenderer()"),
        JSValue::String("Mozilla/Servo".into())
    );

    // Noise: results change, but stay stable for the site.
    set_mode(&servo_test, "noise");
    let noised_data_url = eval_a("fp.dataUrl()");
    assert_ne!(noised_data_url, clean_data_url);
    assert_eq!(eval_a("fp.dataUrl()"), noised_data_url);
    let noised_image = eval_a("fp.imageHash()");
    assert_ne!(noised_image, clean_image);
    assert_eq!(eval_a("fp.imageHash()"), noised_image);
    assert_eq!(eval_a("fp.subRectsMatchFullRead()"), JSValue::Boolean(true));
    // Noise depends on pixel values, not positions, so shifted copies of the
    // same drawing read back the same and cannot be averaged.
    assert_eq!(eval_a("fp.shiftedMatches()"), JSValue::Boolean(true));
    let noised_width = eval_a("fp.textWidth()");
    assert_ne!(noised_width, clean_width);
    assert_eq!(eval_a("fp.textWidth()"), noised_width);
    assert_ne!(eval_a("fp.anchorRatios()"), clean_anchor_ratios);
    // The bias of the ascent's factor is the same at every size, so
    // averaging over sizes does not take it away: every size is off the true
    // ascent in the same direction.
    let ascents = |value: JSValue| -> Vec<f64> {
        let JSValue::String(value) = value else {
            panic!("{value:?}");
        };
        value.split(' ').map(|v| v.parse().unwrap()).collect()
    };
    let differences: Vec<f64> = ascents(eval_a("fp.ascents()"))
        .iter()
        .zip(ascents(clean_ascents))
        .map(|(noised, clean)| noised - clean)
        .collect();
    assert!(
        differences.iter().all(|&difference| difference != 0.0),
        "{differences:?}"
    );
    let signs: Vec<f64> = differences
        .iter()
        .map(|difference| difference.signum())
        .collect();
    assert!(signs.iter().all(|&sign| sign == signs[0]), "{signs:?}");
    let noised_webgl = eval_a("fp.readPixelsHash('webgl')");
    assert_ne!(noised_webgl, clean_webgl);
    assert_eq!(eval_a("fp.readPixelsHash('webgl')"), noised_webgl);
    assert_ne!(eval_a("fp.readPixelsHash('webgl2')"), clean_webgl2);
    assert_eq!(
        eval_a("fp.packBufferMatchesDirectRead()"),
        JSValue::Boolean(true),
    );
    assert_eq!(
        eval_a("fp.unmaskedRenderer()"),
        JSValue::String("Mozilla/Servo".into()),
    );

    // GPU output read back from WebGL 2 and WebGPU buffers is zeroes, and so
    // is a copy of it, while the page's own buffer data is not.
    let noised_feedback = eval_a("fp.transformFeedback()");
    assert_eq!(
        object_field(&noised_feedback, "allZero"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        object_field(&noised_feedback, "copyMatches"),
        JSValue::Boolean(true)
    );
    assert_eq!(eval_a("fp.plainBufferUntouched()"), JSValue::Boolean(true));
    if webgpu_available {
        let noised_gpu = webgpu_readback(&servo_test, &site_a);
        assert_eq!(object_field(&noised_gpu, "allZero"), JSValue::Boolean(true));
        assert_eq!(
            object_field(&noised_gpu, "reorderedAllZero"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&noised_gpu, "repeatedAllZero"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&noised_gpu, "plainUnchanged"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&noised_gpu, "vendor"),
            JSValue::String(String::new())
        );
    }

    // A different site sees different noise, so the two cannot be linked.
    assert_ne!(eval(&servo_test, &site_b, "fp.imageHash()"), noised_image);
    assert_ne!(eval(&servo_test, &site_b, "fp.dataUrl()"), noised_data_url);

    // Block: pixels read back are transparent black.
    set_mode(&servo_test, "block");
    assert_eq!(eval_a("fp.imageAllZero()"), JSValue::Boolean(true));
    // An opaque surface reads back opaque black, also from a cube map face.
    assert_eq!(eval_a("fp.cubeFaceReadAlpha()"), JSValue::Number(255.0));
    assert_eq!(eval_a("fp.dataUrl()"), eval_a("fp.blankDataUrl()"));
    assert_eq!(
        eval_a("fp.readPixelsAllZero('webgl')"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.readPixelsAllZero('webgl2')"),
        JSValue::Boolean(true)
    );
    assert_eq!(
        eval_a("fp.packBufferMatchesDirectRead()"),
        JSValue::Boolean(true),
    );
    assert_eq!(
        object_field(&eval_a("fp.transformFeedback()"), "allZero"),
        JSValue::Boolean(true)
    );
    if webgpu_available {
        let blocked_gpu = webgpu_readback(&servo_test, &site_a);
        assert_eq!(
            object_field(&blocked_gpu, "allZero"),
            JSValue::Boolean(true)
        );
        assert_eq!(
            object_field(&blocked_gpu, "plainUnchanged"),
            JSValue::Boolean(true)
        );
    }

    // An unknown mode protects rather than switching protection off.
    set_mode(&servo_test, "nosie");
    assert_eq!(eval_a("fp.imageHash()"), noised_image);

    // Font allowlist. Find a named family that is installed: one whose text is
    // a different width from the generic fallback.
    set_mode(&servo_test, "off");
    let width_in = |family: &str| eval_a(&format!("fp.textWidthIn({family:?})"));
    let fallback_width = width_in("monospace");
    let installed = [
        "DejaVu Sans",
        "Liberation Sans",
        "Noto Sans",
        "Arial",
        "Helvetica",
        "Segoe UI",
    ]
    .into_iter()
    .map(|name| (name, format!("\"{name}\", monospace")))
    .filter(|(_, family)| width_in(family) != fallback_width)
    .collect::<Vec<_>>();
    match installed.first().cloned() {
        Some((name, family)) => {
            let installed_width = width_in(&family);
            let set_allowlist = |enabled: bool, list: &str| {
                servo_test
                    .servo()
                    .set_preference("privacy_font_allowlist_enabled", PrefValue::Bool(enabled));
                servo_test
                    .servo()
                    .set_preference("privacy_font_allowlist", PrefValue::Str(list.into()));
            };
            // Not on the list: behaves as if not installed.
            set_allowlist(true, "Some Other Font");
            assert_eq!(width_in(&family), fallback_width, "{name} should be hidden");
            // On the list, in any case: visible again.
            set_allowlist(true, &format!("Some Other Font, {}", name.to_uppercase()));
            assert_eq!(
                width_in(&family),
                installed_width,
                "{name} should be visible"
            );
            // Off: visible.
            set_allowlist(false, "Some Other Font");
            assert_eq!(width_in(&family), installed_width);

            // A face for this family from another installed font through
            // `local()`, loaded while the allowlist is off: once the
            // allowlist hides its source, the family is the system font
            // again, rather than no font.
            if let Some((source, _)) = installed
                .iter()
                .skip(1)
                .find(|(_, other)| width_in(other) != installed_width)
            {
                assert_eq!(
                    eval_a(&format!("fp.addLocalFace({name:?}, {source:?})")),
                    JSValue::Boolean(true)
                );
                let loaded = (0..10_000).any(|_| width_in(&family) != installed_width);
                assert!(loaded, "the face from local({source}) should load");
                set_allowlist(true, name);
                assert_eq!(
                    width_in(&family),
                    installed_width,
                    "{name} should fall back to the system font"
                );
                set_allowlist(false, "");
                assert_eq!(eval_a("fp.removeLocalFace()"), JSValue::Boolean(true));

                // A family with a regular face from this font and a bold one
                // from the other: once the allowlist hides the bold face's
                // source, bold text uses the regular face, rather than no
                // face of the family.
                assert_eq!(
                    eval_a(&format!("fp.addTwoFaceFamily({name:?}, {source:?})")),
                    JSValue::Boolean(true)
                );
                let bold_width = || eval_a("fp.boldTextWidthIn('\"Two Face Test\", monospace')");
                let bold_fallback = eval_a("fp.boldTextWidthIn('monospace')");
                let loaded = (0..10_000).any(|_| bold_width() != bold_fallback);
                assert!(loaded, "the two-face family should load");
                set_allowlist(true, name);
                assert_ne!(
                    bold_width(),
                    bold_fallback,
                    "bold text should use the family's regular face"
                );
                set_allowlist(false, "");
                assert_eq!(eval_a("fp.removeTwoFaceFamily()"), JSValue::Boolean(true));
            } else {
                eprintln!("Skipping the local() allowlist check: one candidate font is installed");
            }
        },
        None => eprintln!("Skipping the font allowlist checks: no candidate font is installed"),
    }

    drop(site_a);
    drop(site_b);
    drop(servo_test);
}
