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
//! We defeat it by perturbing the pixels on readback: the least significant
//! bit of one colour element is flipped in a sparse, pseudo-random set of
//! pixels. The perturbation is keyed, so it is:
//!
//! - **stable** for a given key, so reading the same canvas twice yields the
//!   same bytes and averaging repeated reads cannot remove it;
//! - **different** across keys, so a key per (session, origin) prevents
//!   cross-site linking.
//!
//! In four-element pixels, fully transparent pixels and the alpha element are
//! left alone, so blank canvases still read back as blank and transparency
//! checks keep working.

use euclid::default::Point2D;

use crate::{Snapshot, SnapshotAlphaMode, SnapshotPixelFormat};

/// About one pixel in `1 << FLIP_DENSITY_SHIFT` is perturbed.
const FLIP_DENSITY_SHIFT: u32 = 4;

/// <https://prng.di.unimi.it/splitmix64.c>
fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// How the pixels passed to [`add_fingerprint_noise`] are laid out.
///
/// A pixel is `elements_per_pixel` elements of `bytes_per_element` bytes, in
/// native byte order, as WebGL's `readPixels` writes them. Packed formats such
/// as `UNSIGNED_SHORT_5_6_5` or `UNSIGNED_INT_2_10_10_10_REV` are one element
/// per pixel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NoiseLayout {
    pub bytes_per_element: usize,
    pub elements_per_pixel: usize,
    /// The bit of an element's value to flip: the least significant bit of a
    /// colour component. 0 except for packed formats whose lowest bits hold
    /// alpha, such as `UNSIGNED_SHORT_5_5_5_1`.
    pub flip_bit: u32,
}

impl NoiseLayout {
    /// Four 8-bit elements with alpha last: RGBA8 or BGRA8.
    pub const RGBA8: Self = Self {
        bytes_per_element: 1,
        elements_per_pixel: 4,
        flip_bit: 0,
    };

    fn bytes_per_pixel(&self) -> usize {
        self.bytes_per_element * self.elements_per_pixel
    }

    /// How many leading elements are colour. With two elements the second may
    /// be alpha (`LUMINANCE_ALPHA`), so only the first is touched.
    fn colour_elements(&self) -> usize {
        match self.elements_per_pixel {
            0..=2 => 1,
            _ => 3,
        }
    }

    /// The byte offset within an element, and the mask within that byte, of
    /// `flip_bit`. With the default bit 0 this is the least significant bit:
    /// for integers, normalized integers, and floats alike, flipping it is the
    /// smallest change the format can represent.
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

/// Perturb pixels in place, keyed by `key`.
///
/// `bytes` holds tightly packed rows of `width` pixels laid out as `layout`,
/// copied from the surface rectangle whose first pixel is at `origin`. The
/// noise depends on `key` and each pixel's position in the surface only, so
/// reading the same pixels again, through any rectangle, gives the same bytes.
/// Keying on the position in `bytes` instead would let a page read 1x1
/// rectangles and get the noise of pixel 0 every time.
pub fn add_fingerprint_noise(
    bytes: &mut [u8],
    layout: NoiseLayout,
    width: u32,
    origin: Point2D<u32>,
    key: u64,
) {
    let bytes_per_pixel = layout.bytes_per_pixel();
    let Some((flip_byte, flip_mask)) = layout.flip_position() else {
        return;
    };
    if width == 0 || bytes_per_pixel == 0 {
        return;
    }
    let mask = (1u64 << FLIP_DENSITY_SHIFT) - 1;
    let alpha =
        (layout.elements_per_pixel == 4).then(|| 3 * layout.bytes_per_element..bytes_per_pixel);
    for (index, pixel) in bytes.chunks_exact_mut(bytes_per_pixel).enumerate() {
        if let Some(alpha) = &alpha &&
            pixel[alpha.clone()].iter().all(|&byte| byte == 0)
        {
            continue;
        }
        let x = u64::from(origin.x) + (index as u64 % u64::from(width));
        let y = u64::from(origin.y) + (index as u64 / u64::from(width));
        let bits = splitmix64(key ^ splitmix64(x ^ splitmix64(y)));
        if bits & mask != 0 {
            continue;
        }
        let element = ((bits >> FLIP_DENSITY_SHIFT) % layout.colour_elements() as u64) as usize;
        pixel[element * layout.bytes_per_element + flip_byte] ^= flip_mask;
    }
}

/// A factor within 0.001% to 0.009% of 1, never exactly 1, by which to scale
/// the metrics of one `measureText` call. `subject` should identify what was
/// measured (the text and the font), so measuring the same thing again gives
/// the same result while different measurements are scaled differently.
pub fn text_metrics_noise_scale(key: u64, subject: u64) -> f64 {
    let bits = splitmix64(key ^ splitmix64(subject));
    let magnitude = (1 + bits % 9) as f64 * 1e-5;
    if bits & (1 << 63) == 0 {
        1.0 + magnitude
    } else {
        1.0 - magnitude
    }
}

/// Domain separator, so buffer noise never lines up with pixel noise.
const BUFFER_NOISE_DOMAIN: u64 = 0x6275_6666_6572_6e7a;

/// Perturb a range of a GPU buffer in place, keyed by `key`. `bytes` is the
/// part of the buffer that starts at byte `buffer_offset`.
///
/// Buffer contents have no known layout, so the buffer is treated as 4-byte
/// elements aligned to the start of the buffer, which matches 32-bit floats and
/// integers and RGBA8 texels. The least significant bit of a sparse, keyed set
/// of elements is flipped. Elements that are entirely zero (as far as `bytes`
/// covers them) are left alone. The noise depends on each element's position
/// in the buffer, so any sub-range reads back the same bytes as a full read.
pub fn add_buffer_fingerprint_noise(bytes: &mut [u8], buffer_offset: u64, key: u64) {
    let low_byte = if cfg!(target_endian = "little") { 0 } else { 3 };
    let mask = (1u64 << FLIP_DENSITY_SHIFT) - 1;
    let end = buffer_offset + bytes.len() as u64;
    let first_element = buffer_offset / 4;
    let last_element = end.div_ceil(4);
    for element in first_element..last_element {
        let element_start = element * 4;
        let target = element_start + low_byte;
        if target < buffer_offset || target >= end {
            continue;
        }
        let covered = element_start.max(buffer_offset) - buffer_offset..
            (element_start + 4).min(end) - buffer_offset;
        if bytes[covered.start as usize..covered.end as usize]
            .iter()
            .all(|&byte| byte == 0)
        {
            continue;
        }
        let bits = splitmix64(key ^ BUFFER_NOISE_DOMAIN ^ splitmix64(element));
        if bits & mask != 0 {
            continue;
        }
        bytes[(target - buffer_offset) as usize] ^= 1;
    }
}

/// What fingerprinting protection does to data that script reads back from
/// canvases and GPU buffers. Each embedder-facing mode is described on the
/// `privacy_canvas_fingerprint_protection` preference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FingerprintProtection {
    Off,
    /// Add sparse noise keyed by `key`.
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

    /// Protect a snapshot of a canvas region whose top-left pixel is at
    /// `origin` in the canvas.
    pub fn apply_to_snapshot(&self, snapshot: &mut Snapshot, origin: Point2D<u32>) {
        match *self {
            Self::Off => {},
            Self::Noise { key } => snapshot.add_fingerprint_noise(origin, key),
            Self::Block { .. } => snapshot.clear_for_fingerprint_protection(),
        }
    }

    /// Protect tightly packed rows of `width` pixels laid out as `layout`, read
    /// from the surface rectangle whose first pixel is at `origin`.
    pub fn apply_to_pixels(
        &self,
        bytes: &mut [u8],
        layout: NoiseLayout,
        width: u32,
        origin: Point2D<u32>,
    ) {
        match *self {
            Self::Off => {},
            Self::Noise { key } => add_fingerprint_noise(bytes, layout, width, origin, key),
            Self::Block { .. } => bytes.fill(0),
        }
    }

    /// Protect bytes read from a GPU buffer that may hold GPU output, starting
    /// at byte `buffer_offset` of the buffer.
    pub fn apply_to_buffer(&self, bytes: &mut [u8], buffer_offset: u64) {
        match *self {
            Self::Off => {},
            Self::Noise { key } => add_buffer_fingerprint_noise(bytes, buffer_offset, key),
            Self::Block { .. } => bytes.fill(0),
        }
    }

    /// The factor by which to scale text metrics. `subject` identifies what was
    /// measured; see [`text_metrics_noise_scale`].
    pub fn text_metrics_scale(&self, subject: u64) -> f64 {
        match *self {
            Self::Off => 1.0,
            Self::Noise { key } | Self::Block { key } => text_metrics_noise_scale(key, subject),
        }
    }
}

impl Snapshot {
    /// Convert to unpremultiplied pixels and add keyed fingerprinting noise.
    /// `origin` is where this snapshot's top-left pixel sits in the canvas.
    ///
    /// Unpremultiplied data is needed so that flipping a colour bit can never
    /// produce a colour value greater than alpha.
    pub fn add_fingerprint_noise(&mut self, origin: Point2D<u32>, key: u64) {
        let format = self.format();
        let unpremultiplied = match self.alpha_mode() {
            SnapshotAlphaMode::Transparent { .. } => SnapshotAlphaMode::Transparent {
                premultiplied: false,
            },
            SnapshotAlphaMode::AsOpaque { .. } => SnapshotAlphaMode::AsOpaque {
                premultiplied: false,
            },
            SnapshotAlphaMode::Opaque => SnapshotAlphaMode::Opaque,
        };
        self.transform(unpremultiplied, format);
        debug_assert!(matches!(
            format,
            SnapshotPixelFormat::RGBA | SnapshotPixelFormat::BGRA
        ));
        let width = self.size().width;
        add_fingerprint_noise(
            self.as_raw_bytes_mut(),
            NoiseLayout::RGBA8,
            width,
            origin,
            key,
        );
    }

    /// Replace every pixel with transparent black, for the `block` protection
    /// mode.
    pub fn clear_for_fingerprint_protection(&mut self) {
        *self = Snapshot::cleared(self.size());
    }
}

#[cfg(test)]
mod test {
    use euclid::default::Point2D;

    use super::{
        NoiseLayout, add_buffer_fingerprint_noise, add_fingerprint_noise, text_metrics_noise_scale,
    };

    const WIDTH: u32 = 64;

    fn noise(bytes: &mut [u8], key: u64) {
        add_fingerprint_noise(bytes, NoiseLayout::RGBA8, WIDTH, Point2D::zero(), key);
    }

    fn opaque_canvas(pixels: usize) -> Vec<u8> {
        (0..pixels)
            .flat_map(|i| [(i % 251) as u8, (i % 241) as u8, (i % 239) as u8, 255])
            .collect()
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
    fn noise_differs_between_keys() {
        let mut a = opaque_canvas(4096);
        let mut b = a.clone();
        noise(&mut a, 1);
        noise(&mut b, 2);
        assert_ne!(a, b);
    }

    #[test]
    fn noise_is_sparse_and_small() {
        let original = opaque_canvas(4096);
        let mut noised = original.clone();
        noise(&mut noised, 7);
        let mut changed_pixels = 0;
        for (before, after) in original.chunks_exact(4).zip(noised.chunks_exact(4)) {
            assert_eq!(before[3], after[3], "alpha must not change");
            let diff: u32 = before
                .iter()
                .zip(after)
                .map(|(x, y)| x.abs_diff(*y) as u32)
                .sum();
            assert!(diff <= 1, "at most one bit of one channel changes");
            changed_pixels += diff;
        }
        // Expect about 1/16 of 4096 = 256 pixels.
        assert!((128..=512).contains(&changed_pixels), "{changed_pixels}");
    }

    #[test]
    fn transparent_pixels_are_untouched() {
        let mut blank = vec![0u8; 4096 * 4];
        noise(&mut blank, 1234);
        assert!(blank.iter().all(|&b| b == 0));
    }

    #[test]
    fn noise_matches_between_full_and_sub_rect_reads() {
        let mut full = opaque_canvas((WIDTH * WIDTH) as usize);
        let original = full.clone();
        noise(&mut full, 99);
        // Read every pixel through its own 1x1 rectangle.
        for y in 0..WIDTH {
            for x in 0..WIDTH {
                let offset = ((y * WIDTH + x) * 4) as usize;
                let mut pixel = original[offset..offset + 4].to_vec();
                add_fingerprint_noise(&mut pixel, NoiseLayout::RGBA8, 1, Point2D::new(x, y), 99);
                assert_eq!(pixel, full[offset..offset + 4], "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn float_noise_changes_values_by_one_ulp_and_keeps_alpha() {
        let layout = NoiseLayout {
            bytes_per_element: 4,
            elements_per_pixel: 4,
            flip_bit: 0,
        };
        let pixels: Vec<f32> = (0..4096)
            .flat_map(|i| [i as f32 / 4096.0, 0.25, 0.75, 1.0])
            .collect();
        let mut bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_ne_bytes()).collect();
        add_fingerprint_noise(&mut bytes, layout, WIDTH, Point2D::zero(), 5);
        let noised: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let mut changed = 0;
        for (index, (before, after)) in pixels.iter().zip(&noised).enumerate() {
            if index % 4 == 3 {
                assert_eq!(before, after, "alpha must not change");
            }
            let ulps = before.to_bits().abs_diff(after.to_bits());
            assert!(ulps <= 1);
            changed += ulps;
        }
        assert!((128..=512).contains(&changed), "{changed}");
    }

    #[test]
    fn packed_noise_flips_only_the_chosen_bit() {
        // UNSIGNED_SHORT_5_5_5_1: alpha is bit 0, blue's low bit is bit 1.
        let layout = NoiseLayout {
            bytes_per_element: 2,
            elements_per_pixel: 1,
            flip_bit: 1,
        };
        let pixels: Vec<u16> = (0..4096).map(|i| (i * 7) as u16 | 1).collect();
        let mut bytes: Vec<u8> = pixels.iter().flat_map(|v| v.to_ne_bytes()).collect();
        add_fingerprint_noise(&mut bytes, layout, WIDTH, Point2D::zero(), 5);
        let mut changed = 0;
        for (before, after) in pixels.iter().zip(bytes.chunks_exact(2)) {
            let after = u16::from_ne_bytes([after[0], after[1]]);
            assert!(before ^ after == 0 || before ^ after == 0b10);
            changed += u32::from(before != &after);
        }
        assert!((128..=512).contains(&changed), "{changed}");
    }

    #[test]
    fn text_scale_is_stable_small_and_never_one() {
        for subject in 0..1000 {
            let scale = text_metrics_noise_scale(3, subject);
            assert_eq!(scale, text_metrics_noise_scale(3, subject));
            let offset = (scale - 1.0).abs();
            assert!((0.5e-5..1e-4).contains(&offset), "{scale}");
        }
        let differing = (0..100)
            .filter(|&subject| {
                text_metrics_noise_scale(3, subject) != text_metrics_noise_scale(4, subject)
            })
            .count();
        assert!(differing > 50, "{differing}");
    }

    #[test]
    fn buffer_noise_is_one_ulp_per_float_and_matches_sub_ranges() {
        let floats: Vec<f32> = (1..=4096).map(|i| i as f32 * 0.37).collect();
        let original: Vec<u8> = floats.iter().flat_map(|v| v.to_ne_bytes()).collect();
        let mut full = original.clone();
        add_buffer_fingerprint_noise(&mut full, 0, 11);
        let mut changed = 0;
        for (before, after) in original.chunks_exact(4).zip(full.chunks_exact(4)) {
            let before = u32::from_ne_bytes(before.try_into().unwrap());
            let after = u32::from_ne_bytes(after.try_into().unwrap());
            assert!(before.abs_diff(after) <= 1);
            changed += u32::from(before != after);
        }
        assert!((128..=512).contains(&changed), "{changed}");

        // Unaligned and aligned sub-ranges read back the same bytes.
        for (start, len) in [(0, 64), (3, 61), (8, 4000), (1001, 7), (16380, 4)] {
            let mut part = original[start..start + len].to_vec();
            add_buffer_fingerprint_noise(&mut part, start as u64, 11);
            assert_eq!(part, full[start..start + len], "range {start}+{len}");
        }
    }

    #[test]
    fn buffer_noise_leaves_zero_elements_alone() {
        let mut zeroes = vec![0u8; 4096];
        add_buffer_fingerprint_noise(&mut zeroes, 40, 9);
        assert!(zeroes.iter().all(|&b| b == 0));
    }
}
