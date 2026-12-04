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

use std::rc::Rc;

use crow::{JSValue, PrefValue, Preferences, WebView, WebViewBuilder};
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
    ctx.fillText("Crow fp", 4, 20);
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
  textWidth() { return fp.draw().measureText("Crow fingerprinting").width; },
  gl(type) {
    const canvas = document.createElement("canvas");
    canvas.width = 16;
    canvas.height = 16;
    const gl = canvas.getContext(type);
    gl.clearColor(0.2, 0.4, 0.6, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);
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
};
true
"##;

fn page(servo_test: &ServoTest, title: &str) -> WebView {
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let url = format!("data:text/html,<!DOCTYPE html><title>{title}</title>");
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse(&url).unwrap())
        .delegate(delegate)
        .build();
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

fn set_mode(servo_test: &ServoTest, mode: &str) {
    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str(mode.into()),
    );
}

#[test]
fn test_canvas_fingerprint_protection() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences::default();
        preferences.network_http_proxy_uri = String::new();
        preferences.network_https_proxy_uri = String::new();
        preferences.dom_webgl2_enabled = true;
        builder.preferences(preferences)
    });
    // Each data: URL page has its own opaque origin, so these are two sites.
    let site_a = page(&servo_test, "a");
    let site_b = page(&servo_test, "b");
    let eval_a = |script: &str| eval(&servo_test, &site_a, script);

    // Off: record what the page really draws.
    set_mode(&servo_test, "off");
    let clean_data_url = eval_a("fp.dataUrl()");
    let clean_image = eval_a("fp.imageHash()");
    let clean_width = eval_a("fp.textWidth()");
    let clean_webgl = eval_a("fp.readPixelsHash('webgl')");
    let clean_webgl2 = eval_a("fp.readPixelsHash('webgl2')");
    assert_eq!(eval_a("fp.imageHash()"), clean_image);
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
    let noised_width = eval_a("fp.textWidth()");
    assert_ne!(noised_width, clean_width);
    assert_eq!(eval_a("fp.textWidth()"), noised_width);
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

    // A different site sees different noise, so the two cannot be linked.
    assert_ne!(eval(&servo_test, &site_b, "fp.imageHash()"), noised_image);
    assert_ne!(eval(&servo_test, &site_b, "fp.dataUrl()"), noised_data_url);

    // Block: pixels read back are transparent black.
    set_mode(&servo_test, "block");
    assert_eq!(eval_a("fp.imageAllZero()"), JSValue::Boolean(true));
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

    // An unknown mode protects rather than switching protection off.
    set_mode(&servo_test, "nosie");
    assert_eq!(eval_a("fp.imageHash()"), noised_image);

    drop(site_a);
    drop(site_b);
    drop(servo_test);
}
