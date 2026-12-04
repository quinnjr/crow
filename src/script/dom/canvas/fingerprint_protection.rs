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
//!   `pixels::FingerprintProtection`.
//! - `block`: pixels read back are zeroes too. Text metrics get the same keyed
//!   scaling as in `noise`.
//!
//! Any other value means `noise`, so a mistyped value leaves protection on.
//!
//! The key mixes a session secret, the top-level site, and the origin of the
//! global that reads. A site therefore sees stable results for the session,
//! while a third-party frame embedded on two sites sees different results on
//! each and cannot use them to link the visits.

use std::sync::LazyLock;

use net_traits::pub_domains::Site;
use pixels::{FingerprintProtection, Snapshot, stable_fingerprint_hash};
use servo_config::pref;
use servo_url::ImmutableOrigin;

use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::dedicatedworkerglobalscope::DedicatedWorkerGlobalScope;
use crate::dom::globalscope::GlobalScope;
use crate::dom::window::Window;
use crate::dom::workerglobalscope::WorkerGlobalScope;

/// The protection that applies to data read back by `global`.
pub(crate) fn fingerprint_protection(global: &GlobalScope) -> FingerprintProtection {
    // Copy the mode out first: `key_for` reads preferences too, and a second
    // read lock taken while this one is held can deadlock with a writer.
    let mode = pref!(privacy_canvas_fingerprint_protection);
    match mode.as_str() {
        "" | "off" => FingerprintProtection::Off,
        "block" => FingerprintProtection::Block {
            key: key_for(global),
        },
        _ => FingerprintProtection::Noise {
            key: key_for(global),
        },
    }
}

/// Protect a canvas snapshot that `global` is about to read back.
pub(crate) fn protect_readback(global: &GlobalScope, snapshot: &mut Snapshot) {
    fingerprint_protection(global).apply_to_snapshot(snapshot);
}

/// The factor by which to scale the `measureText` metrics of `text` in `font`;
/// see `pixels::text_metrics_noise_scale`.
///
/// This defeats hashing of exact canvas text metrics, but not comparing them
/// with the unprotected width of the same text laid out in the DOM. Font
/// detection is addressed by `privacy_font_allowlist_enabled` instead.
pub(crate) fn text_metrics_scale(global: &GlobalScope, text: &str, font: &str) -> f64 {
    let protection = fingerprint_protection(global);
    if protection.is_off() {
        return 1.0;
    }
    let hash = |value: &str| stable_fingerprint_hash(0, value.as_bytes());
    protection.text_metrics_scale(hash(font), hash(text))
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

/// <https://fetch.spec.whatwg.org/#determine-the-network-partition-key>. A
/// dedicated worker uses the top-level site of the global that created it.
///
/// Service and shared workers serve every client of their origin, on any site,
/// so they use their own origin: their key is the same on every site that
/// embeds them. Such a worker can link those visits through its own state
/// anyway, as it is not partitioned by top-level site.
pub(crate) fn top_level_site(global: &GlobalScope) -> Site {
    if let Some(window) = global.downcast::<Window>() &&
        let Some(site) = window.Document().determine_the_network_partition_key()
    {
        return site;
    }
    if let Some(worker) = global.downcast::<DedicatedWorkerGlobalScope>() &&
        let Some(site) = worker.upcast::<WorkerGlobalScope>().top_level_site()
    {
        return site.clone();
    }
    let top_level_origin = global
        .top_level_creation_url()
        .map(|url| url.origin())
        .unwrap_or_else(|| global.origin().immutable().clone());
    Site::from_origin(&top_level_origin)
}

/// A serialization of `origin` that identifies it.
fn origin_identity(origin: &ImmutableOrigin) -> String {
    match origin {
        ImmutableOrigin::Tuple(..) => origin.ascii_serialization().into_owned(),
        // Each opaque origin is unique, and its serialization is "null".
        ImmutableOrigin::Opaque(..) => format!("{origin:?}"),
    }
}

/// The key, from a hash with a fixed algorithm, so that an embedder that
/// stores `privacy_fingerprinting_key` gets the same results from later builds.
fn key_for(global: &GlobalScope) -> u64 {
    let site = match top_level_site(global) {
        Site::Opaque(origin) => origin_identity(&origin),
        Site::Tuple { scheme, host } => format!("{scheme}://{host}"),
    };
    let origin = origin_identity(global.origin().immutable());
    let key = stable_fingerprint_hash(session_secret(), site.as_bytes());
    stable_fingerprint_hash(key, origin.as_bytes())
}
