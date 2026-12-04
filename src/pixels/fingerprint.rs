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
//! bit of one colour channel is flipped in a sparse, pseudo-random set of
//! pixels. The perturbation is keyed, so it is:
//!
//! - **stable** for a given key, so reading the same canvas twice yields the
//!   same bytes and averaging repeated reads cannot remove it;
//! - **different** across keys, so a key per (session, origin) prevents
//!   cross-site linking.
//!
//! Fully transparent pixels and the alpha channel are left alone, so blank
//! canvases still read back as blank and transparency checks keep working.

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

/// Perturb straight-alpha 4-byte pixels in place, keyed by `key`.
///
/// `bytes` holds rows of `width` pixels with alpha in the fourth byte (RGBA or
/// BGRA), copied from the canvas rectangle whose top-left corner is `origin`.
/// The noise depends on `key` and each pixel's position in the canvas only, so
/// reading the same pixels again, through any rectangle, gives the same bytes.
/// Keying on the position in `bytes` instead would let a page read 1x1
/// rectangles and get the noise of pixel 0 every time.
pub fn add_fingerprint_noise(bytes: &mut [u8], width: u32, origin: Point2D<u32>, key: u64) {
    if width == 0 {
        return;
    }
    let mask = (1u64 << FLIP_DENSITY_SHIFT) - 1;
    for (index, pixel) in bytes.chunks_exact_mut(4).enumerate() {
        if pixel[3] == 0 {
            continue;
        }
        let x = u64::from(origin.x) + (index as u64 % u64::from(width));
        let y = u64::from(origin.y) + (index as u64 / u64::from(width));
        let bits = splitmix64(key ^ splitmix64(x ^ splitmix64(y)));
        if bits & mask != 0 {
            continue;
        }
        let channel = ((bits >> FLIP_DENSITY_SHIFT) % 3) as usize;
        pixel[channel] ^= 1;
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
        add_fingerprint_noise(self.as_raw_bytes_mut(), width, origin, key);
    }
}

#[cfg(test)]
mod test {
    use euclid::default::Point2D;

    use super::add_fingerprint_noise;

    const WIDTH: u32 = 64;

    fn noise(bytes: &mut [u8], key: u64) {
        add_fingerprint_noise(bytes, WIDTH, Point2D::zero(), key);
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
                add_fingerprint_noise(&mut pixel, 1, Point2D::new(x, y), 99);
                assert_eq!(pixel, full[offset..offset + 4], "pixel ({x}, {y})");
            }
        }
    }
}
