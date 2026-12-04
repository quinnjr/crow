/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection.
//!
//! The `privacy_canvas_fingerprint_protection` pref selects a mode:
//!
//! - `off` (or empty): pixels and text metrics are returned unchanged.
//! - `noise`: pixels read back by script get sparse keyed noise (see
//!   `pixels::add_fingerprint_noise`) and `measureText` results are scaled by
//!   a tiny keyed factor.
//! - `block`: pixels read back by script are transparent black. Text metrics
//!   get the same keyed scaling as in `noise`.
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
use pixels::{NoiseLayout, Snapshot};
use servo_config::pref;

use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::globalscope::GlobalScope;
use crate::dom::window::Window;

/// What to do to canvas data that script reads back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CanvasFingerprintProtection {
    Off,
    /// Add noise keyed by the contained value.
    Noise(u64),
    Block,
}

impl CanvasFingerprintProtection {
    /// The protection that applies to data read back by `global`.
    pub(crate) fn for_global(global: &GlobalScope) -> Self {
        match pref!(privacy_canvas_fingerprint_protection).as_str() {
            "" | "off" => Self::Off,
            "block" => Self::Block,
            _ => Self::Noise(key_for(global)),
        }
    }

    pub(crate) fn is_off(&self) -> bool {
        *self == Self::Off
    }

    /// Protect a snapshot of a canvas region whose top-left pixel is at
    /// `origin` in the canvas.
    pub(crate) fn apply_to_snapshot(&self, snapshot: &mut Snapshot, origin: Point2D<u32>) {
        match *self {
            Self::Off => {},
            Self::Noise(key) => snapshot.add_fingerprint_noise(origin, key),
            Self::Block => snapshot.clear_for_fingerprint_protection(),
        }
    }

    /// Protect tightly packed rows of `width` pixels laid out as `layout`, read
    /// from the surface rectangle whose first pixel is at `origin`.
    pub(crate) fn apply_to_pixels(
        &self,
        bytes: &mut [u8],
        layout: NoiseLayout,
        width: u32,
        origin: Point2D<u32>,
    ) {
        match *self {
            Self::Off => {},
            Self::Noise(key) => pixels::add_fingerprint_noise(bytes, layout, width, origin, key),
            Self::Block => bytes.fill(0),
        }
    }

    /// The factor by which to scale the metrics of `text` measured in `font`.
    pub(crate) fn text_metrics_scale(&self, global: &GlobalScope, text: &str, font: &str) -> f64 {
        if self.is_off() {
            return 1.0;
        }
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        font.hash(&mut hasher);
        pixels::text_metrics_noise_scale(key_for(global), hasher.finish())
    }
}

/// Protect a canvas snapshot that `global` is about to read back. `origin` is
/// where the snapshot's top-left pixel sits in the canvas.
pub(crate) fn protect_readback(
    global: &GlobalScope,
    snapshot: &mut Snapshot,
    origin: Point2D<u32>,
) {
    CanvasFingerprintProtection::for_global(global).apply_to_snapshot(snapshot, origin);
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
