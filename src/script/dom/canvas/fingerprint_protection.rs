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
//! - `noise`: pixels read back by script, and GPU buffer contents that may hold
//!   GPU output, get sparse keyed noise; `measureText` results are scaled by a
//!   small factor keyed by the font. See `pixels::FingerprintProtection`.
//! - `block`: those pixels and buffer contents are zeroes. Text metrics get
//!   the same keyed scaling as in `noise`.
//!
//! Any other value means `noise`, so a mistyped value leaves protection on.
//!
//! The key mixes a session secret, the top-level site, and the origin of the
//! global that reads. A site therefore sees stable results for the session,
//! while a third-party frame embedded on two sites sees different results on
//! each and cannot use them to link the visits.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use euclid::default::Point2D;
use net_traits::pub_domains::Site;
use pixels::{FingerprintProtection, Snapshot};
use servo_config::pref;

use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::globalscope::GlobalScope;
use crate::dom::window::Window;

/// The protection that applies to data read back by `global`.
pub(crate) fn fingerprint_protection(global: &GlobalScope) -> FingerprintProtection {
    match pref!(privacy_canvas_fingerprint_protection).as_str() {
        "" | "off" => FingerprintProtection::Off,
        "block" => FingerprintProtection::Block {
            key: key_for(global),
        },
        _ => FingerprintProtection::Noise {
            key: key_for(global),
        },
    }
}

/// Protect a canvas snapshot that `global` is about to read back. `origin` is
/// where the snapshot's top-left pixel sits in the canvas.
pub(crate) fn protect_readback(
    global: &GlobalScope,
    snapshot: &mut Snapshot,
    origin: Point2D<u32>,
) {
    fingerprint_protection(global).apply_to_snapshot(snapshot, origin);
}

/// The factor by which to scale `measureText` metrics in `font`. It depends on
/// the font only; see `pixels::text_metrics_noise_scale`.
///
/// This defeats hashing of exact canvas text metrics, but not comparing them
/// with the unprotected width of the same text laid out in the DOM. Font
/// detection is addressed by `privacy_font_allowlist_enabled` instead.
pub(crate) fn text_metrics_scale(global: &GlobalScope, font: &str) -> f64 {
    let protection = fingerprint_protection(global);
    if protection.is_off() {
        return 1.0;
    }
    let mut hasher = DefaultHasher::new();
    font.hash(&mut hasher);
    protection.text_metrics_scale(hasher.finish())
}

/// Used when the embedder has not set `privacy_fingerprinting_key`, which
/// `Servo::new` normally does. Then the key is only stable within this process.
static FALLBACK_SECRET: LazyLock<u64> = LazyLock::new(rand::random);

fn session_secret() -> u64 {
    match pref!(privacy_fingerprinting_key) {
        0 => *FALLBACK_SECRET,
        key => key,
    }
}

/// <https://fetch.spec.whatwg.org/#determine-the-network-partition-key>, with a
/// fallback for globals that are not windows.
fn top_level_site(global: &GlobalScope) -> Site {
    if let Some(window) = global.downcast::<Window>() &&
        let Some(site) = window.Document().determine_the_network_partition_key()
    {
        return site;
    }
    let top_level_origin = global
        .top_level_creation_url()
        .map(|url| url.origin())
        .unwrap_or_else(|| global.origin().immutable().clone());
    Site::from_origin(&top_level_origin)
}

fn key_for(global: &GlobalScope) -> u64 {
    let mut hasher = DefaultHasher::new();
    session_secret().hash(&mut hasher);
    top_level_site(global).hash(&mut hasher);
    global.origin().immutable().hash(&mut hasher);
    hasher.finish()
}
