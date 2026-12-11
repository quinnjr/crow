/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection.
//!
//! The `privacy_canvas_fingerprint_protection` pref selects a mode:
//!
//! - `off` (or empty): data is returned unchanged.
//! - `noise`: pixels read back by script get sparse keyed noise, and
//!   `measureText` results are scaled by small keyed factors. GPU buffer
//!   contents that may hold GPU output read back as zeroes. See
//!   `crate::pixels::FingerprintProtection`.
//! - `block`: pixels read back are black: transparent, or opaque for a surface
//!   without alpha. Text metrics get the same keyed scaling as in `noise`.
//!
//! Any other value means `noise`, so a mistyped value leaves protection on.
//! Values are case-insensitive.
//!
//! The key is derived from a session secret and the top-level site, and is
//! shared by every frame on a page. A site therefore sees stable results for
//! the session, while a third-party frame embedded on two sites sees different
//! results on each and cannot use them to link the visits. Where the top-level
//! site is not known, pixels are blocked and text metrics rounded instead.

use std::sync::LazyLock;

use crate::config::prefs;
use crate::net_traits::pub_domains::Site;
use crate::pixels::{
    FingerprintProtection, Snapshot, keyed_fingerprint_hash, stable_fingerprint_hash,
};
use crate::script::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::serviceworkerglobalscope::ServiceWorkerGlobalScope;
use crate::script::dom::window::Window;
use crate::script::dom::workerglobalscope::WorkerGlobalScope;

/// The protection that applies to data read back by `global`.
pub(crate) fn fingerprint_protection(global: &GlobalScope) -> FingerprintProtection {
    protection_and_site_known(global).0
}

/// The protection for `global`, and whether its top-level site is known.
fn protection_and_site_known(global: &GlobalScope) -> (FingerprintProtection, bool) {
    // Read both preferences under one guard, and release it before deriving the
    // key: a second read lock taken while one is held can deadlock with a
    // waiting writer.
    let (block, secret) = {
        let prefs = prefs::get();
        let mode = prefs.privacy_canvas_fingerprint_protection.trim();
        let block = if mode.is_empty() || mode.eq_ignore_ascii_case("off") {
            return (FingerprintProtection::Off, true);
        } else {
            mode.eq_ignore_ascii_case("block")
        };
        (block, prefs.privacy_fingerprinting_key)
    };
    let secret = match secret {
        0 => *FALLBACK_SECRET,
        secret => secret,
    };
    let (key, site_known) = global.fingerprinting_key(secret, || key_for(global, secret));
    // Without a known top-level site there is no key that is both stable and
    // unshared with other sites, so noise could be averaged or would link
    // sites: block instead.
    let protection = if block || !site_known {
        FingerprintProtection::Block { key }
    } else {
        FingerprintProtection::Noise { key }
    };
    (protection, site_known)
}

/// Protect a canvas snapshot that `global` is about to read back.
pub(crate) fn protect_readback(global: &GlobalScope, snapshot: &mut Snapshot) {
    fingerprint_protection(global).apply_to_snapshot(snapshot);
}

/// The measured quantities that come from the first font alone, not the text:
/// the ascent, descent and baselines.
const TEXT_INDEPENDENT_METRICS: [usize; 5] = [5, 6, 9, 10, 11];

/// How to protect the quantities `measureText` measures before taking them
/// relative to the anchor: the advance (0), the bounding box's left (1),
/// right (2), bottom (3) and top (4) edges, the ascent (5), the descent (6),
/// and the hanging (9), alphabetic (10) and ideographic (11) baselines. 7 and
/// 8 are unused.
pub(crate) enum TextMetricsProtection {
    Off,
    /// Scale each quantity by its own factor.
    Scale([f64; 12]),
    /// Round each quantity to a multiple of this many pixels, a sixteenth of
    /// the font size and at least one, or to six significant bits, whichever
    /// is coarser. Used where the top-level site is not known: factors keyed
    /// per global could be averaged away by creating many globals, while
    /// rounding gives the same result every time. The grid grows with the
    /// font size and with the value, so measuring huge text, or a long string,
    /// does not make the rounding negligible.
    Round(f64),
}

impl TextMetricsProtection {
    pub(crate) fn apply(&self, metric: usize, value: f64) -> f64 {
        match self {
            Self::Off => value,
            Self::Scale(factors) => value * factors[metric],
            Self::Round(grid) => {
                // About 1.5% of the value: 2 to the power of its exponent,
                // less 5.
                let relative = if value == 0.0 || !value.is_finite() {
                    0.0
                } else {
                    2f64.powi(value.abs().log2().floor() as i32 - 5)
                };
                let grid = grid.max(relative);
                (value / grid).round() * grid
            },
        }
    }
}

/// How to protect the quantities `measureText` measures for `text` in a font
/// of `size` app units: by factors, one per quantity, unless the top-level
/// site is not known. `fonts` gives four stable hashes, and is only called
/// when protection is on: of the system fonts that draw the text, without
/// their sizes; of the first font, which alone sets the quantities that do not
/// depend on the text, also without its size; of the first font's whole
/// descriptor, size included; and of the whole descriptors, sizes included,
/// of the fonts that draw each run. See
/// `crate::pixels::text_metrics_noise_scale`. Each quantity has its own factor, so
/// that dividing one by another does not cancel the noise.
///
/// The fonts that draw the text are hashed without their sizes, so that the
/// per-font part of their factors, a bias, stays the same however many sizes a
/// page averages over; the per-string part is keyed by the run descriptors, so
/// that dividing measurements at two sizes, or with and without synthesized
/// small caps, does not cancel it either. Likewise the first font's identity
/// sets the bias of its factors, and its descriptor and the size, not the
/// text, which they do not depend on, key the rest, so that measurements at
/// two sizes or weights neither share them nor average the bias away.
///
/// The quantities that come from the first font alone get factors that do not
/// depend on the text: varying from string to string, they would show that
/// protection is on, and give a page as many samples of one true value as it
/// liked.
///
/// This defeats hashing of exact canvas text metrics, but not comparing them
/// with the unprotected width of the same text laid out in the DOM. Font
/// detection is addressed by `privacy_font_allowlist_enabled` instead. Web
/// fonts do not count towards the key: their metrics come from their files,
/// not the machine, and a page could make many, under any names.
pub(crate) fn text_metrics_protection(
    global: &GlobalScope,
    text: &str,
    size: i32,
    fonts: impl FnOnce() -> (u64, u64, u64, u64),
) -> TextMetricsProtection {
    let (protection, site_known) = protection_and_site_known(global);
    if protection.is_off() {
        return TextMetricsProtection::Off;
    }
    if !site_known {
        // `size` is in app units, 60 to a pixel.
        return TextMetricsProtection::Round((f64::from(size) / 60.0 / 16.0).max(1.0));
    }
    let (text_fonts, first_font, first_font_descriptor, run_sizes) = fonts();
    let size = stable_fingerprint_hash(0, &size.to_le_bytes());
    let first_font_variant = stable_fingerprint_hash(size, &first_font_descriptor.to_le_bytes());
    let text = stable_fingerprint_hash(
        stable_fingerprint_hash(size, &run_sizes.to_le_bytes()),
        text.as_bytes(),
    );
    TextMetricsProtection::Scale(std::array::from_fn(|metric| {
        if TEXT_INDEPENDENT_METRICS.contains(&metric) {
            protection.text_metrics_scale(
                first_font,
                stable_fingerprint_hash(first_font_variant, &[metric as u8]),
            )
        } else {
            protection
                .text_metrics_scale(text_fonts, stable_fingerprint_hash(text, &[metric as u8]))
        }
    }))
}

/// Used if `privacy_fingerprinting_key` is 0, which `prefs::set` normally
/// prevents. Then the key is only stable within this process.
static FALLBACK_SECRET: LazyLock<u64> = LazyLock::new(|| rand::random::<u64>().max(1));

/// <https://fetch.spec.whatwg.org/#determine-the-network-partition-key>.
/// Dedicated and shared workers use the top-level site of the global that
/// created them. Shared workers are partitioned by that site, so clients on two
/// sites do not share one.
///
/// Service workers serve every client of their origin, on any site, so they
/// use their own origin: their key is the same on every site that embeds them.
/// Such a worker can link those visits through its own state anyway, as it is
/// not partitioned by top-level site.
///
/// `None` when the top-level site is not known here, as for a frame whose
/// top-level document is in another process and whose ancestor origins are not
/// recorded. Falling back to the global's own site would give a cross-site
/// frame the same key on every site that embeds it.
pub(crate) fn top_level_site(global: &GlobalScope) -> Option<Site> {
    // As `Document::determine_the_network_partition_key`, without its
    // assertion that a top-level origin is known: starting a worker asks for
    // this, and must not panic where the origin of a remote top-level document
    // is not known here.
    // Not the top-level creation URL: Servo sets it to a frame's own URL.
    if let Some(window) = global.downcast::<Window>() {
        return window.Document().top_level_site();
    }
    if let Some(worker) = global.downcast::<WorkerGlobalScope>() {
        if worker.is::<ServiceWorkerGlobalScope>() {
            return Some(Site::from_origin(global.origin().immutable()));
        }
        return worker.top_level_site().cloned();
    }
    None
}

/// The key, from a keyed hash with a fixed algorithm, so that an embedder that
/// stores `privacy_fingerprinting_key` gets the same results from later builds,
/// and a page that works out its own key learns nothing about the secret, and
/// so nothing about the keys of other sites.
///
/// It depends on the top-level site only, so every frame on a page shares it,
/// whatever its own site: a page could otherwise read the same pixels in frames
/// from many sites it controls, and vote the differently keyed noise away. A
/// frame and its top-level page can already exchange what they read, so a key
/// per frame would not keep them apart either.
///
/// Returns whether the top-level site is known, and if not, a key of this
/// global's own, which is not stable but links nothing. An opaque top-level
/// origin counts as unknown: it is new on every load, so a key from it would
/// change with every reload and could be averaged.
fn key_for(global: &GlobalScope, secret: u64) -> (u64, bool) {
    match top_level_site(global) {
        Some(Site::Tuple { scheme, host }) => (
            keyed_fingerprint_hash(secret, format!("{scheme}://{host}").as_bytes()),
            true,
        ),
        Some(Site::Opaque(..)) | None => (rand::random(), false),
    }
}
