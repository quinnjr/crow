/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection.
//!
//! Canvas fingerprinting draws text and shapes to a canvas and hashes the
//! pixels read back. Small differences in fonts, antialiasing, and GPU drivers
//! make that hash stable per machine and different across machines.
//!
//! In `Noise` mode one element of a sparse, pseudo-random set of pixels is
//! moved by the smallest step its format allows. Whether and how a pixel moves
//! depends only on the key and on the pixel's value, read in RGBA order. So the
//! noise is:
//!
//! - **stable** for a given key: reading the same pixels again, through any
//!   rectangle, readback path, or row order, gives the same bytes, so a page
//!   cannot average repeated or shifted reads. One exception: WebGL
//!   `readPixels` noises translucent pixels of a premultiplied drawing buffer
//!   as they are stored, premultiplied, while snapshot paths such as
//!   `toDataURL` noise them unpremultiplied. Each is stable, but comparing the
//!   two shows which translucent pixels got noise;
//! - **different** across keys, so a key per (session, site) prevents
//!   cross-site linking;
//! - **not masked off by rounding** arbitrary content: 8-bit values move by +1
//!   or -1, not by flipping their lowest bit, so a page that clears or rounds
//!   away low bits still sees the change in some pixels. Content whose values
//!   are already coarse, as a page can draw on purpose, or as a WebGL
//!   attachment with fewer than 8 bits per channel or a shader that rounds
//!   its output gives, can be rounded back exactly. That is one of the ways a
//!   script written to undo the noise can; `block` is the robust mode.
//!
//! Noise stops scripts that hash what they read back. It is not proof against
//! a script built to remove it: such a script can draw the same content in
//! several colours, which the noise treats as different pixels, and vote. The
//! `Block` mode, which returns no pixels at all, is the robust choice.
//!
//! Pixels whose bytes are all zero are left alone, so blank canvases still
//! read back as blank, and alpha is only changed when it is neither 0 nor the
//! maximum, so transparency and opacity checks keep working.

use crate::pixels::{Snapshot, SnapshotAlphaMode, SnapshotPixelFormat};

/// About one pixel in `1 << FLIP_DENSITY_SHIFT` is perturbed.
const FLIP_DENSITY_SHIFT: u32 = 4;

/// The largest pixel [`add_fingerprint_noise`] handles: four 32-bit floats.
const MAX_BYTES_PER_PIXEL: usize = 16;

/// <https://prng.di.unimi.it/splitmix64.c>
fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Mix `bytes` into `seed`.
fn mix_bytes(seed: u64, bytes: &[u8]) -> u64 {
    bytes
        .chunks(8)
        .fold(splitmix64(seed ^ bytes.len() as u64), |hash, chunk| {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            splitmix64(hash ^ u64::from_le_bytes(word))
        })
}

/// A keyed pseudorandom function of `bytes` under `secret`: SipHash-2-4, a fixed
/// algorithm, so results stay the same in later builds. Unlike
/// [`stable_fingerprint_hash`], a value it returns reveals nothing about the
/// secret, so a page that recovers its own key learns nothing about the keys of
/// other sites.
pub fn keyed_fingerprint_hash(secret: u64, bytes: &[u8]) -> u64 {
    use std::hash::Hasher;
    let mut hasher = siphasher::sip::SipHasher24::new_with_keys(secret, splitmix64(secret));
    hasher.write(bytes);
    hasher.finish()
}

/// Domain separators for [`keyed_noise_bits`], so that the noise of pixels
/// and of each part of a text factor are independent functions of the key.
const PIXEL_DOMAIN: u64 = 0x7069_7865_6c6e_6f69;
const TEXT_FONT_DOMAIN: u64 = 0x7465_7874_666f_6e74;

/// Noise bits for `bytes` under `key` in `domain`: SipHash-1-3, a keyed
/// pseudorandom function, so that however many outputs a page learns, by
/// comparing noised results with values it knows, it cannot work out the key
/// and so undo the noise. Fast enough to run for every pixel read back, and a
/// fixed algorithm, so results stay the same in later builds.
fn keyed_noise_bits(key: u64, domain: u64, bytes: &[u8]) -> u64 {
    use std::hash::Hasher;
    let mut hasher = siphasher::sip::SipHasher13::new_with_keys(key, domain);
    hasher.write(bytes);
    hasher.finish()
}

/// Mix `bytes` into `seed` with a fixed algorithm, so results stay the same in
/// later builds. It is fast but invertible: never use it where its output must
/// hide `seed`, such as deriving a key from a secret; use
/// [`keyed_fingerprint_hash`] there.
pub fn stable_fingerprint_hash(seed: u64, bytes: &[u8]) -> u64 {
    mix_bytes(seed, bytes)
}

/// How the pixels passed to [`add_fingerprint_noise`] are laid out.
///
/// A pixel is `elements_per_pixel` elements of `bytes_per_element` bytes, in
/// native byte order, as WebGL's `readPixels` writes them. Packed formats such
/// as `UNSIGNED_SHORT_5_6_5` or `UNSIGNED_INT_2_10_10_10_REV` are one element
/// per pixel.
///
/// [`FingerprintProtection::apply_to_pixels`], which the engine reads back
/// through, noises only 8-bit layouts and blocks wider ones in both modes.
/// Wider layouts still say how to block them: `special_mask` tells floats from
/// integers for an opaque alpha. `add_fingerprint_noise` also handles them,
/// with `flip_bit`, but nothing in the engine calls it with them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NoiseLayout {
    pub bytes_per_element: usize,
    pub elements_per_pixel: usize,
    /// The bit of an element's value to flip in elements wider than a byte:
    /// the least significant bit of a colour component. 0 except for packed
    /// formats whose lowest bits hold alpha, such as `UNSIGNED_SHORT_5_5_5_1`.
    pub flip_bit: u32,
    /// Whether the first and third elements are blue and red, as in BGRA.
    /// Pixels are read in RGBA order either way, so that the same pixel gets
    /// the same noise whichever way it is read back.
    pub swap_red_blue: bool,
    /// For a floating-point type, the exponent bits of the component that
    /// holds `flip_bit`, such as `0x7F80_0000` for `f32` or `0x7C00` for half
    /// floats: when they are all set, the component is an infinity or NaN, and
    /// is left alone. 0 for integer types.
    pub special_mask: u32,
    /// Whether colour is premultiplied by alpha, so that no colour element
    /// exceeds alpha. Noise then keeps it so: an element above alpha could
    /// only be noise. Unpremultiplied colour, and output a shader laid out as
    /// it liked, can exceed alpha, and moves as a whole.
    pub premultiplied: bool,
    /// Whether the elements are unnormalized integers, as `readPixels` with
    /// an `*_INTEGER` format returns, rather than normalized values. 8-bit
    /// integers may be signed, which noise would wrap from 127 to -128.
    pub integer: bool,
}

impl NoiseLayout {
    /// The native-endian bytes of an opaque alpha element, as GL reads it back
    /// from a surface without alpha: 255 for 8-bit elements, 1.0 for
    /// floating-point ones, and 1 for wider integers. 8-bit integer reads,
    /// whose alpha GL reads as 1, are not offered, so no layout has them.
    fn opaque_alpha(&self) -> [u8; 4] {
        match (self.bytes_per_element, self.special_mask) {
            (1, _) => [255, 0, 0, 0],
            (2, 0) => {
                let [a, b] = 1u16.to_ne_bytes();
                [a, b, 0, 0]
            },
            (2, _) => {
                // 1.0 as a half-precision float.
                let [a, b] = 0x3C00u16.to_ne_bytes();
                [a, b, 0, 0]
            },
            (4, 0) => 1u32.to_ne_bytes(),
            (4, _) => 1.0f32.to_ne_bytes(),
            _ => [0; 4],
        }
    }

    /// Four 8-bit elements in RGBA order.
    pub const RGBA8: Self = Self {
        bytes_per_element: 1,
        elements_per_pixel: 4,
        flip_bit: 0,
        swap_red_blue: false,
        special_mask: 0,
        premultiplied: false,
        integer: false,
    };

    /// Four 8-bit elements in BGRA order.
    pub const BGRA8: Self = Self {
        swap_red_blue: true,
        ..Self::RGBA8
    };

    fn bytes_per_pixel(&self) -> usize {
        self.bytes_per_element * self.elements_per_pixel
    }

    /// How many leading elements are colour. With two elements the second may
    /// be alpha (`LUMINANCE_ALPHA`), so only the first is.
    fn colour_elements(&self) -> usize {
        match self.elements_per_pixel {
            0..=2 => 1,
            _ => 3,
        }
    }

    /// The index of the alpha element, for four-element layouts.
    fn alpha_element(&self) -> Option<usize> {
        (self.elements_per_pixel == 4).then_some(3)
    }

    /// The index in `pixel` of the element that is element `index` in RGBA
    /// order.
    fn physical(&self, index: usize) -> usize {
        match index {
            0 | 2 if self.swap_red_blue && self.elements_per_pixel >= 3 => 2 - index,
            _ => index,
        }
    }

    /// The byte offset within an element, and the mask within that byte, of
    /// `flip_bit`.
    fn flip_position(&self) -> Option<(usize, u8)> {
        let byte = (self.flip_bit / 8) as usize;
        if byte >= self.bytes_per_element {
            return None;
        }
        let byte = if cfg!(target_endian = "little") {
            byte
        } else {
            self.bytes_per_element - 1 - byte
        };
        Some((byte, 1 << (self.flip_bit % 8)))
    }
}

/// Perturb pixels in place, keyed by `key`. `bytes` holds pixels laid out as
/// `layout`; trailing bytes that do not make a whole pixel are left alone.
///
/// The noise of each pixel depends only on `key` and the pixel's value, so the
/// same pixel value reads back the same wherever it is in the image, and
/// whatever rectangle, row order, or channel order it is read through.
pub fn add_fingerprint_noise(bytes: &mut [u8], layout: NoiseLayout, key: u64) {
    let bytes_per_pixel = layout.bytes_per_pixel();
    let Some((flip_byte, flip_mask)) = layout.flip_position() else {
        return;
    };
    if bytes_per_pixel == 0 || bytes_per_pixel > MAX_BYTES_PER_PIXEL {
        return;
    }
    let element_size = layout.bytes_per_element;
    let mask = (1u64 << FLIP_DENSITY_SHIFT) - 1;
    let mut rgba = [0u8; MAX_BYTES_PER_PIXEL];
    for pixel in bytes.chunks_exact_mut(bytes_per_pixel) {
        // Leave blank pixels alone, so that a blank canvas reads back blank:
        // transparent black, and opaque black.
        if pixel.iter().all(|&byte| byte == 0) || is_opaque_black(pixel, layout) {
            continue;
        }
        // Hash the pixel in RGBA order.
        for index in 0..layout.elements_per_pixel {
            let from = layout.physical(index) * element_size;
            rgba[index * element_size..(index + 1) * element_size]
                .copy_from_slice(&pixel[from..from + element_size]);
        }
        let bits = keyed_noise_bits(key, PIXEL_DOMAIN, &rgba[..bytes_per_pixel]);
        if bits & mask != 0 {
            continue;
        }
        let bits = bits >> FLIP_DENSITY_SHIFT;

        if element_size != 1 {
            let element = (bits % layout.colour_elements() as u64) as usize;
            let start = layout.physical(element) * element_size;
            let element = &mut pixel[start..start + element_size];
            if !is_float_special(element, layout.special_mask) {
                element[flip_byte] ^= flip_mask;
            }
            continue;
        }
        noise_8bit_pixel(pixel, layout, bits);
    }
}

/// Whether `pixel` has 8-bit elements, colour 0, and alpha 255.
fn is_opaque_black(pixel: &[u8], layout: NoiseLayout) -> bool {
    let Some(alpha) = layout.alpha_element() else {
        return false;
    };
    layout.bytes_per_element == 1 &&
        pixel[layout.physical(alpha)] == 255 &&
        (0..layout.colour_elements()).all(|index| pixel[layout.physical(index)] == 0)
}

/// Whether the component of `element` that holds the flip bit is an infinity or
/// NaN of a floating-point type, whose exponent bits `special_mask` gives: all
/// set. Flipping a mantissa bit of an infinity would make it NaN, so such
/// elements are left alone. A `special_mask` of 0 means an integer type.
fn is_float_special(element: &[u8], special_mask: u32) -> bool {
    if special_mask == 0 {
        return false;
    }
    let value = match *element {
        [a, b] => u32::from(u16::from_ne_bytes([a, b])),
        [a, b, c, d] => u32::from_ne_bytes([a, b, c, d]),
        _ => return false,
    };
    value & special_mask == special_mask
}

/// Move the colour of `pixel`, or its alpha, by one, as chosen by `bits`.
///
/// Colour moves as a whole: every colour element moves by the same step, so
/// grey stays grey and the noise does not show as one element differing from
/// the others. An element at the end of its range in the chosen direction stays
/// put. Alpha is a candidate when it is strictly between 0 and 255, and then
/// stays so. For a premultiplied layout, a move that would turn a valid
/// premultiplied pixel (colour no greater than alpha) into an invalid one is
/// not made, since WebGL can read premultiplied pixels back.
fn noise_8bit_pixel(pixel: &mut [u8], layout: NoiseLayout, bits: u64) {
    let mut colour_indices = [0; 3];
    for (index, slot) in colour_indices
        .iter_mut()
        .enumerate()
        .take(layout.colour_elements())
    {
        *slot = layout.physical(index);
    }
    let colours = &colour_indices[..layout.colour_elements()];
    let alpha_index = layout.alpha_element().map(|index| layout.physical(index));
    let alpha = alpha_index.map(|index| pixel[index]);
    let max_colour = colours.iter().map(|&index| pixel[index]).max().unwrap_or(0);
    let min_colour = colours.iter().map(|&index| pixel[index]).min().unwrap_or(0);
    let translucent = alpha.is_some_and(|alpha| (1..255).contains(&alpha));
    let up_bit = bits & (1 << 32) == 0;

    if translucent && bits.is_multiple_of(4) {
        let (Some(index), Some(alpha)) = (alpha_index, alpha) else {
            return;
        };
        let up = match alpha {
            1 => true,
            254 => false,
            _ => up_bit,
        };
        let new = if up { alpha + 1 } else { alpha - 1 };
        // Alpha must not drop below the colour of a valid premultiplied pixel.
        if !(layout.premultiplied && alpha >= max_colour && new < max_colour) {
            pixel[index] = new;
        }
        return;
    }

    let up = if max_colour == 0 {
        true
    } else if min_colour == 255 {
        false
    } else {
        up_bit
    };
    // A premultiplied colour moves as a whole or not at all: if moving it up
    // would take any element that moves above alpha, it stays put, rather
    // than move only the others, which would mark the pixel as noised.
    if up &&
        layout.premultiplied &&
        let Some(alpha) = alpha &&
        colours.iter().any(|&index| {
            let old = pixel[index];
            old == alpha && old < 255 && (old != 0 || max_colour == 0)
        })
    {
        return;
    }
    for &index in colours {
        let old = pixel[index];
        // A colour element at 0 stays there unless the whole colour is black,
        // so moving a pure primary up, or a red-only read of an R8
        // framebuffer, does not mark which pixels got noise.
        if up && old == 0 && max_colour != 0 {
            continue;
        }
        let new = if up {
            old.checked_add(1)
        } else {
            old.checked_sub(1)
        };
        let Some(new) = new else {
            continue;
        };
        pixel[index] = new;
    }
}

/// Domain separator, so the per-text part of a text factor is independent of
/// the per-font one.
const TEXT_NOISE_DOMAIN: u64 = 0x7465_7874_6e6f_6973;

/// Domain separator, so the per-font spread is independent of the per-font
/// base offset and sign.
const TEXT_SPREAD_DOMAIN: u64 = 0x7370_7265_6164_7478;

/// A number in [0, 1) from the top 53 bits of `bits`.
fn unit_interval(bits: u64) -> f64 {
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

/// The factor by which to scale a `measureText` metric. `text` is a hash of
/// the string and of which metric it is, and `font` a hash of the font. Its
/// offset from 1 has a sign and a base of 0.1% to 0.3% chosen per font, so
/// averaging many strings in one font leaves a bias, plus a part chosen per
/// string and metric, so dividing two measurements in one font, or two
/// metrics of one measurement, does not cancel out. The per-string part is 0
/// to a spread of 0.05% to 0.15%, also chosen per font. The parts never
/// cancel each other, and the offset is large enough that rounding to the
/// 1/60 px layout grid does not undo it for text wider than about 8 px.
///
/// The base and spread take any value in their ranges, not a few public
/// steps: measuring many strings of one true width W shows W·(1 ± base) and,
/// from the largest minus the smallest, W·spread, which with both unknown
/// does not give W.
///
/// This defeats hashing exact metrics. Measuring many strings and solving for
/// per-glyph widths can still estimate them, and text laid out in the page is
/// not scaled at all; font detection is what the font allowlist is for.
pub fn text_metrics_noise_scale(key: u64, font: u64, text: u64) -> f64 {
    let font_bits = keyed_noise_bits(key, TEXT_FONT_DOMAIN, &font.to_le_bytes());
    let spread_bits = keyed_noise_bits(key, TEXT_SPREAD_DOMAIN, &font.to_le_bytes());
    let mut font_and_text = [0; 16];
    font_and_text[..8].copy_from_slice(&font.to_le_bytes());
    font_and_text[8..].copy_from_slice(&text.to_le_bytes());
    let text_bits = keyed_noise_bits(key, TEXT_NOISE_DOMAIN, &font_and_text);
    let base = 1e-3 + unit_interval(font_bits) * 2e-3;
    let spread = 0.5e-3 + unit_interval(spread_bits) * 1e-3;
    let magnitude = base + (text_bits % 101) as f64 / 100.0 * spread;
    if spread_bits & 1 == 0 {
        1.0 + magnitude
    } else {
        1.0 - magnitude
    }
}

/// What fingerprinting protection does to data that script reads back from
/// canvases and GPU buffers. Each embedder-facing mode is described on the
/// `privacy_canvas_fingerprint_protection` preference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FingerprintProtection {
    Off,
    /// Add sparse noise keyed by `key` to pixels; zero GPU buffers.
    Noise {
        key: u64,
    },
    /// Return zeroes. `key` still keys text metric scaling.
    Block {
        key: u64,
    },
}

impl FingerprintProtection {
    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }

    /// Protect a snapshot of a canvas region.
    pub fn apply_to_snapshot(&self, snapshot: &mut Snapshot) {
        match *self {
            Self::Off => {},
            Self::Noise { key } => snapshot.add_fingerprint_noise(key),
            Self::Block { .. } => snapshot.clear_for_fingerprint_protection(),
        }
    }

    /// `bytes`, protected as `apply_to_pixels` does, copied only if protection
    /// is on.
    pub fn protect_pixels<'a>(
        &self,
        bytes: &'a [u8],
        layout: NoiseLayout,
        opaque: bool,
    ) -> std::borrow::Cow<'a, [u8]> {
        if self.is_off() {
            return std::borrow::Cow::Borrowed(bytes);
        }
        let mut bytes = bytes.to_vec();
        self.apply_to_pixels(&mut bytes, layout, opaque);
        std::borrow::Cow::Owned(bytes)
    }

    /// Protect pixels laid out as `layout`. `opaque` says whether they come
    /// from a surface without alpha, which `Block` then fills with opaque black
    /// where the layout has 8-bit alpha.
    ///
    /// `Noise` noises only normalized 8-bit layouts of one, three or four
    /// elements; two elements may be red and green or luminance and alpha,
    /// which noise cannot tell apart, so it would leave one of them exact.
    /// Wider, integer, and floating-point
    /// pixels come from shaders that can lay a result out as they like, such
    /// as copying it into every channel, which small perturbations of one
    /// element cannot hide, so they are blocked as GPU buffers are.
    pub fn apply_to_pixels(&self, bytes: &mut [u8], layout: NoiseLayout, opaque: bool) {
        match *self {
            Self::Off => {},
            Self::Noise { key }
                if layout.bytes_per_element == 1 &&
                    !layout.integer &&
                    layout.elements_per_pixel != 2 =>
            {
                add_fingerprint_noise(bytes, layout, key)
            },
            Self::Noise { .. } | Self::Block { .. } => {
                bytes.fill(0);
                if let (true, Some(alpha)) = (opaque, layout.alpha_element()) {
                    let one = layout.opaque_alpha();
                    let size = layout.bytes_per_element;
                    let start = layout.physical(alpha) * size;
                    for pixel in bytes.chunks_exact_mut(layout.bytes_per_pixel()) {
                        pixel[start..start + size].copy_from_slice(&one[..size]);
                    }
                }
            },
        }
    }

    /// Protect bytes read from a GPU buffer that may hold GPU output.
    ///
    /// They are zeroed in both modes. A shader decides how its output is laid
    /// out in a buffer, so it can put results in bytes that any small
    /// perturbation we choose leaves alone, or spread one result over several
    /// differently perturbed copies and vote.
    pub fn apply_to_buffer(&self, bytes: &mut [u8]) {
        if !self.is_off() {
            bytes.fill(0);
        }
    }

    /// The factor by which to scale the metrics of the text identified by
    /// `text` in the font identified by `font`; see
    /// [`text_metrics_noise_scale`].
    pub fn text_metrics_scale(&self, font: u64, text: u64) -> f64 {
        match *self {
            Self::Off => 1.0,
            Self::Noise { key } | Self::Block { key } => text_metrics_noise_scale(key, font, text),
        }
    }
}

impl Snapshot {
    /// Convert to unpremultiplied pixels and add keyed fingerprinting noise.
    ///
    /// Unpremultiplied data is what script reads back, and is needed so that
    /// moving a colour value can never make it greater than alpha.
    pub fn add_fingerprint_noise(&mut self, key: u64) {
        let format = self.format();
        let unpremultiplied = match self.alpha_mode() {
            SnapshotAlphaMode::Transparent { .. } => SnapshotAlphaMode::Transparent {
                premultiplied: false,
            },
            // The alpha of an opaque snapshot is ignored, so make it 255 rather
            // than let it vary the noise of one visible colour, or take a step
            // that would not show.
            SnapshotAlphaMode::AsOpaque { .. } | SnapshotAlphaMode::Opaque => {
                SnapshotAlphaMode::Opaque
            },
        };
        self.transform(unpremultiplied, format);
        // transform() leaves a snapshot that is already opaque as it is,
        // alpha too: make every opaque snapshot's alpha 255.
        if unpremultiplied == SnapshotAlphaMode::Opaque {
            for pixel in self.as_raw_bytes_mut().as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
        }
        let layout = match format {
            SnapshotPixelFormat::RGBA => NoiseLayout::RGBA8,
            SnapshotPixelFormat::BGRA => NoiseLayout::BGRA8,
        };
        add_fingerprint_noise(self.as_raw_bytes_mut(), layout, key);
    }

    /// Replace every pixel with black, for the `block` protection mode: opaque
    /// for an opaque snapshot, which can hold no other alpha, and transparent
    /// otherwise.
    pub fn clear_for_fingerprint_protection(&mut self) {
        match self.alpha_mode() {
            SnapshotAlphaMode::Transparent { .. } => *self = Snapshot::cleared(self.size()),
            alpha_mode @ (SnapshotAlphaMode::Opaque | SnapshotAlphaMode::AsOpaque { .. }) => {
                let pixels = self.size().area() as usize;
                let data = [0, 0, 0, 255].repeat(pixels);
                *self = Snapshot::from_vec(self.size(), self.format(), alpha_mode, data);
            },
        }
    }
}

#[cfg(test)]
mod test {
    use euclid::default::Size2D;

    use super::{
        FingerprintProtection, NoiseLayout, add_fingerprint_noise, text_metrics_noise_scale,
    };
    use crate::pixels::{Snapshot, SnapshotAlphaMode, SnapshotPixelFormat};

    fn noise(bytes: &mut [u8], key: u64) {
        add_fingerprint_noise(bytes, NoiseLayout::RGBA8, key);
    }

    fn opaque_canvas(pixels: usize) -> Vec<u8> {
        (0..pixels)
            .flat_map(|i| [(i % 251) as u8, (i % 241) as u8, (i % 239) as u8, 255])
            .collect()
    }

    fn changed_pixels(a: &[u8], b: &[u8], bytes_per_pixel: usize) -> usize {
        a.chunks_exact(bytes_per_pixel)
            .zip(b.chunks_exact(bytes_per_pixel))
            .filter(|(a, b)| a != b)
            .count()
    }

    #[test]
    fn noise_is_deterministic_for_a_key() {
        let mut a = opaque_canvas(4096);
        let mut b = a.clone();
        noise(&mut a, 42);
        noise(&mut b, 42);
        assert_eq!(a, b);
    }

    #[test]
    fn different_keys_give_different_noise() {
        let mut a = opaque_canvas(4096);
        let mut b = a.clone();
        noise(&mut a, 1);
        noise(&mut b, 2);
        assert_ne!(a, b);
    }

    #[test]
    fn noise_is_sparse_and_moves_colour_together_by_one() {
        let original = opaque_canvas(4096);
        let mut noised = original.clone();
        noise(&mut noised, 7);
        let changed = changed_pixels(&original, &noised, 4);
        // About 1 in 16; allow wide bounds.
        assert!((100..600).contains(&changed), "{changed}");
        for (before, after) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(noised.as_chunks::<4>().0.iter())
        {
            let deltas: Vec<i16> = before
                .iter()
                .zip(after)
                .map(|(&a, &b)| i16::from(b) - i16::from(a))
                .collect();
            assert_eq!(deltas[3], 0, "opaque alpha must not change");
            // Every colour element that moved, moved by the same step.
            let moved: Vec<i16> = deltas[..3].iter().copied().filter(|&d| d != 0).collect();
            assert!(moved.iter().all(|&d| d == 1) || moved.iter().all(|&d| d == -1));
        }
    }

    #[test]
    fn zero_elements_stay_zero_in_coloured_pixels() {
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| [(i % 255) as u8 + 1, 0, 0, 255])
            .collect();
        let mut noised = original.clone();
        noise(&mut noised, 11);
        assert_ne!(original, noised);
        for pixel in noised.as_chunks::<4>().0.iter() {
            assert_eq!(pixel[1..], [0, 0, 255], "{pixel:?}");
        }
    }

    #[test]
    fn clip_handles_the_most_negative_origin() {
        use euclid::default::{Point2D, Size2D};
        assert_eq!(
            crate::pixels::clip(
                Point2D::new(i32::MIN, i32::MIN),
                Size2D::new(1, 1),
                Size2D::new(4, 4)
            ),
            None
        );
    }

    #[test]
    fn grey_stays_grey() {
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| {
                let grey = (i % 256) as u8;
                [grey, grey, grey, 255 - (i / 256) as u8]
            })
            .collect();
        let mut noised = original.clone();
        noise(&mut noised, 31);
        assert_ne!(original, noised);
        for pixel in noised.as_chunks::<4>().0.iter() {
            assert!(pixel[0] == pixel[1] && pixel[1] == pixel[2], "{pixel:?}");
        }
    }

    #[test]
    fn blank_pixels_are_untouched() {
        let mut blank = vec![0u8; 4096 * 4];
        noise(&mut blank, 3);
        assert!(blank.iter().all(|&b| b == 0));
    }

    #[test]
    fn noise_depends_on_value_not_position() {
        // The same image shifted by any number of pixels, or with its rows
        // reversed as WebGL reads them, gets the same noise.
        let image = opaque_canvas(4096);
        let mut noised = image.clone();
        noise(&mut noised, 5);
        let mut shifted: Vec<u8> = [&image[4 * 17..], &image[..4 * 17]].concat();
        noise(&mut shifted, 5);
        assert_eq!(shifted, [&noised[4 * 17..], &noised[..4 * 17]].concat());
        let mut reversed: Vec<u8> = image
            .as_chunks::<256>()
            .0
            .iter()
            .rev()
            .flatten()
            .copied()
            .collect();
        noise(&mut reversed, 5);
        let expected: Vec<u8> = noised
            .as_chunks::<256>()
            .0
            .iter()
            .rev()
            .flatten()
            .copied()
            .collect();
        assert_eq!(reversed, expected);
    }

    #[test]
    fn bgra_and_rgba_reads_of_a_pixel_agree() {
        let rgba = opaque_canvas(4096);
        let mut bgra: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect();
        let mut noised_rgba = rgba;
        noise(&mut noised_rgba, 9);
        add_fingerprint_noise(&mut bgra, NoiseLayout::BGRA8, 9);
        let back: Vec<u8> = bgra
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect();
        assert_eq!(back, noised_rgba);
    }

    #[test]
    fn clearing_the_low_bit_does_not_remove_noise() {
        let original = opaque_canvas(4096);
        let mut noised = original.clone();
        noise(&mut noised, 11);
        let mask = |bytes: &[u8]| bytes.iter().map(|b| b & 0xFE).collect::<Vec<_>>();
        assert_ne!(mask(&original), mask(&noised));
    }

    #[test]
    fn alpha_and_colour_in_translucent_pixels_are_noised() {
        // Antialiased text on a transparent canvas: the information is in
        // alpha, and in WebGL colour can come with alpha 0.
        let original: Vec<u8> = (0..4096)
            .flat_map(|i| [0, 0, (i / 253) as u8, (i % 253) as u8 + 1])
            .chain((0..4096).flat_map(|i| [(i % 251) as u8 | 1, 7, 9, 0]))
            .collect();
        let mut noised = original.clone();
        noise(&mut noised, 13);
        let (text, zero_alpha) = original.split_at(4096 * 4);
        let (noised_text, noised_zero_alpha) = noised.split_at(4096 * 4);
        assert_ne!(
            text.iter().skip(3).step_by(4).collect::<Vec<_>>(),
            noised_text.iter().skip(3).step_by(4).collect::<Vec<_>>(),
            "translucent alpha must be noised"
        );
        assert_ne!(zero_alpha, noised_zero_alpha);
        for (before, after) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(noised.as_chunks::<4>().0.iter())
        {
            // Alpha never becomes 0 or 255, nor leaves either.
            assert_eq!(before[3] == 0, after[3] == 0);
            assert_eq!(before[3] == 255, after[3] == 255);
        }
    }

    #[test]
    fn valid_premultiplied_pixels_stay_valid() {
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| {
                let alpha = (i % 254) as u8 + 1;
                let red = alpha.min((i / 254 * 16).min(255) as u8);
                [red, alpha / 2, alpha, alpha]
            })
            .collect();
        let mut noised = original.clone();
        let layout = NoiseLayout {
            premultiplied: true,
            ..NoiseLayout::RGBA8
        };
        add_fingerprint_noise(&mut noised, layout, 23);
        assert_ne!(original, noised);
        for (before, pixel) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(noised.as_chunks::<4>().0.iter())
        {
            assert!(pixel[..3].iter().all(|&c| c <= pixel[3]), "{pixel:?}");
            // Colour moves as a whole: every element moves by the same step,
            // except one at 0 that stays there.
            let steps: Vec<i16> = (0..3)
                .filter(|&index| before[index] != 0)
                .map(|index| i16::from(pixel[index]) - i16::from(before[index]))
                .collect();
            assert!(
                steps.iter().all(|&step| step == steps[0]),
                "{before:?} {pixel:?}"
            );
        }
    }

    #[test]
    fn unpremultiplied_colour_moves_as_a_whole_above_alpha() {
        // Colour above alpha, as unpremultiplied pixels read back from a 2D
        // canvas can be, still moves every element together.
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| {
                let alpha = (i % 200) as u8 + 20;
                [alpha + 30, alpha + 10, alpha - 10, alpha]
            })
            .collect();
        let mut noised = original.clone();
        noise(&mut noised, 31);
        assert_ne!(original, noised);
        for (before, after) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(noised.as_chunks::<4>().0.iter())
        {
            let steps: Vec<i16> = (0..3)
                .map(|index| i16::from(after[index]) - i16::from(before[index]))
                .collect();
            assert!(
                steps.iter().all(|&step| step == steps[0]),
                "{before:?} {after:?}"
            );
        }
    }

    #[test]
    fn block_mode_reads_opaque_floats_as_opaque_black() {
        let mut bytes = vec![0x55u8; 16 * 8];
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 4,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0x7F80_0000,
            premultiplied: false,
            integer: false,
        };
        FingerprintProtection::Block { key: 1 }.apply_to_pixels(&mut bytes, layout, true);
        for pixel in bytes.as_chunks::<16>().0.iter() {
            let values: Vec<f32> = pixel
                .as_chunks::<4>()
                .0
                .iter()
                .map(|value| f32::from_ne_bytes(*value))
                .collect();
            assert_eq!(values, [0.0, 0.0, 0.0, 1.0]);
        }
    }

    #[test]
    fn noise_mode_blocks_wide_elements() {
        let mut bytes: Vec<u8> = (1..=4096u32).flat_map(|v| v.to_ne_bytes()).collect();
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 4,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0,
            premultiplied: false,
            integer: false,
        };
        FingerprintProtection::Noise { key: 3 }.apply_to_pixels(&mut bytes, layout, false);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn noise_mode_blocks_two_element_layouts() {
        let mut bytes: Vec<u8> = (0..4096u32).map(|v| (v % 251) as u8 + 1).collect();
        let layout = NoiseLayout {
            elements_per_pixel: 2,
            ..NoiseLayout::RGBA8
        };
        FingerprintProtection::Noise { key: 3 }.apply_to_pixels(&mut bytes, layout, false);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn noise_mode_blocks_8_bit_integer_elements() {
        // Signed 8-bit integers would wrap from 127 to -128.
        let mut bytes = vec![127u8; 4096];
        let layout = NoiseLayout {
            integer: true,
            ..NoiseLayout::RGBA8
        };
        FingerprintProtection::Noise { key: 3 }.apply_to_pixels(&mut bytes, layout, false);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn noise_reads_opaque_snapshots_with_alpha_255() {
        // Alpha that an opaque snapshot ignores must not vary its noise.
        let size = Size2D::new(64, 64);
        let pixels = |alpha: u8| {
            let data: Vec<u8> = (0..4096u32)
                .flat_map(|v| [(v % 251) as u8, (v / 16) as u8, 7, alpha])
                .collect();
            let mut snapshot = Snapshot::from_vec(
                size,
                SnapshotPixelFormat::RGBA,
                SnapshotAlphaMode::Opaque,
                data,
            );
            snapshot.add_fingerprint_noise(5);
            snapshot.as_raw_bytes().to_vec()
        };
        let opaque = pixels(255);
        assert_eq!(pixels(9), opaque);
        assert!(
            opaque
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
    }

    #[test]
    fn block_mode_keeps_opaque_snapshots_opaque() {
        let size = Size2D::new(4, 2);
        let pixels = |alpha_mode| {
            let mut snapshot = Snapshot::from_vec(
                size,
                SnapshotPixelFormat::BGRA,
                alpha_mode,
                [10, 20, 30, 255].repeat(8),
            );
            snapshot.clear_for_fingerprint_protection();
            snapshot.as_raw_bytes().to_vec()
        };
        assert_eq!(pixels(SnapshotAlphaMode::Opaque), [0, 0, 0, 255].repeat(8));
        assert_eq!(
            pixels(SnapshotAlphaMode::Transparent {
                premultiplied: true
            }),
            [0; 32]
        );
    }

    #[test]
    fn infinities_stay_infinite() {
        let floats: Vec<f32> = (0..4096 * 4)
            .map(|i| match i % 3 {
                0 => f32::INFINITY,
                1 => f32::NEG_INFINITY,
                _ => i as f32 * 0.37,
            })
            .collect();
        let mut bytes: Vec<u8> = floats.iter().flat_map(|v| v.to_ne_bytes()).collect();
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 4,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0x7F80_0000,
            premultiplied: false,
            integer: false,
        };
        add_fingerprint_noise(&mut bytes, layout, 29);
        for (before, after) in floats.iter().zip(bytes.as_chunks::<4>().0.iter()) {
            let after = f32::from_ne_bytes(*after);
            if before.is_infinite() {
                assert_eq!(*before, after);
            }
        }
    }

    #[test]
    fn wide_elements_flip_the_lowest_bit() {
        // RGBA32F: one float in about 16 pixels changes by one ULP.
        let floats: Vec<f32> = (1..=4096 * 4).map(|i| i as f32 * 0.37).collect();
        let original: Vec<u8> = floats.iter().flat_map(|v| v.to_ne_bytes()).collect();
        let mut noised = original.clone();
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 4,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0,
            premultiplied: false,
            integer: false,
        };
        add_fingerprint_noise(&mut noised, layout, 17);
        let changed = changed_pixels(&original, &noised, 16);
        assert!((100..600).contains(&changed), "{changed}");
        for (a, b) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(noised.as_chunks::<4>().0.iter())
        {
            let a = u32::from_ne_bytes(*a);
            let b = u32::from_ne_bytes(*b);
            assert!(a == b || a ^ b == 1);
        }
    }

    #[test]
    fn keyed_hash_is_stable_and_depends_on_the_secret() {
        let hash = super::keyed_fingerprint_hash(7, b"https://example.com");
        assert_eq!(
            hash,
            super::keyed_fingerprint_hash(7, b"https://example.com")
        );
        assert_ne!(
            hash,
            super::keyed_fingerprint_hash(8, b"https://example.com")
        );
        assert_ne!(
            hash,
            super::keyed_fingerprint_hash(7, b"https://example.org")
        );
    }

    #[test]
    fn opaque_black_is_left_alone() {
        let original = [0, 0, 0, 255].repeat(4096);
        for key in 0..64 {
            let mut noised = original.clone();
            noise(&mut noised, key);
            assert_eq!(original, noised, "key {key}");
        }
    }

    #[test]
    fn packed_float_infinities_stay_infinite() {
        // UNSIGNED_INT_10F_11F_11F_REV: red is an 11-bit float in bits 0 to 10,
        // with its exponent in bits 6 to 10. Make red infinite in every pixel.
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| ((i << 11) | 0x7C0).to_ne_bytes())
            .collect();
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 1,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0x7C0,
            premultiplied: false,
            integer: false,
        };
        let mut noised = original.clone();
        add_fingerprint_noise(&mut noised, layout, 23);
        assert_eq!(original, noised);
    }

    #[test]
    fn integer_elements_are_noised_whatever_their_bits() {
        // UNSIGNED_INT_2_10_10_10_REV with blue near its maximum: bits 23 to 30
        // set, as in an f32 infinity, must not stop an integer type's noise.
        let original: Vec<u8> = (0..4096u32)
            .flat_map(|i| (0x7F80_0000 | (i << 1)).to_ne_bytes())
            .collect();
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 1,
            flip_bit: 0,
            swap_red_blue: false,
            special_mask: 0,
            premultiplied: false,
            integer: false,
        };
        let mut noised = original.clone();
        add_fingerprint_noise(&mut noised, layout, 37);
        assert_ne!(original, noised);
    }

    #[test]
    fn packed_formats_flip_the_given_bit() {
        // UNSIGNED_SHORT_5_5_5_1: bit 0 is alpha, bit 1 the lowest blue bit.
        let original: Vec<u8> = (1..=4096u16).flat_map(|v| v.to_ne_bytes()).collect();
        let mut noised = original.clone();
        let layout = NoiseLayout {
            bytes_per_element: 2,
            elements_per_pixel: 1,
            flip_bit: 1,
            swap_red_blue: false,
            special_mask: 0,
            premultiplied: false,
            integer: false,
        };
        add_fingerprint_noise(&mut noised, layout, 19);
        assert_ne!(original, noised);
        for (a, b) in original
            .as_chunks::<2>()
            .0
            .iter()
            .zip(noised.as_chunks::<2>().0.iter())
        {
            let a = u16::from_ne_bytes(*a);
            let b = u16::from_ne_bytes(*b);
            assert!(a == b || a ^ b == 2);
        }
    }

    #[test]
    fn text_scale_is_stable_and_survives_layout_rounding() {
        for font in 0..100 {
            for text in 0..10 {
                let scale = text_metrics_noise_scale(3, font, text);
                assert_eq!(scale, text_metrics_noise_scale(3, font, text));
                let offset = (scale - 1.0).abs();
                assert!((0.999e-3..=4.501e-3).contains(&offset), "{scale}");
                // A 20 px width moves by at least one 1/60 px layout unit.
                let width = 20.0 * scale;
                assert_ne!((width * 60.0_f64).round() / 60.0, 20.0, "{scale}");
            }
        }
    }

    #[test]
    fn text_scale_spread_does_not_reveal_the_true_value() {
        // Across many strings of one true width, the largest factor minus the
        // smallest is the font's spread, which differs by font and key rather
        // than being a public constant that would give the width away.
        let spread = |key, font| {
            let scales: Vec<f64> = (0..5000)
                .map(|text| text_metrics_noise_scale(key, font, text))
                .collect();
            let max = scales.iter().copied().fold(f64::MIN, f64::max);
            let min = scales.iter().copied().fold(f64::MAX, f64::min);
            max - min
        };
        let spreads: Vec<f64> = (0..20).map(|key| spread(key, 1)).collect();
        for (index, a) in spreads.iter().enumerate() {
            assert!((0.499e-3..=1.501e-3).contains(a), "{a}");
            for b in &spreads[index + 1..] {
                assert!((a - b).abs() > 1e-9, "{a} {b}");
            }
        }
        assert!((spread(3, 1) - spread(3, 2)).abs() > 1e-9);
    }

    #[test]
    fn text_scale_ratios_within_a_font_are_noised() {
        // Dividing two measurements in one font cancels the font's part of the
        // offset, but not the per-text parts.
        let ratio = |key, text| {
            text_metrics_noise_scale(key, 1, text) / text_metrics_noise_scale(key, 1, text + 1000)
        };
        let noised = (0..1000).filter(|&text| ratio(3, text) != 1.0).count();
        assert!(noised > 950, "{noised}");
        let differing = (0..1000)
            .filter(|&text| ratio(3, text) != ratio(4, text))
            .count();
        assert!(differing > 950, "{differing}");
    }
}
