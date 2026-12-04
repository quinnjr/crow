/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection: keyed noise on pixel readback.
//!
//! See `pixels::add_fingerprint_noise` for the noise itself. This module picks
//! the key: a random per-process session secret mixed with the origin of the
//! global that reads the pixels, so one site sees stable pixels for the session
//! while two sites see different ones.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use euclid::default::Point2D;
use pixels::Snapshot;
use servo_config::pref;

use crate::dom::globalscope::GlobalScope;

/// Secret mixed into every key. Regenerated each time the process starts.
static SESSION_SECRET: LazyLock<u64> = LazyLock::new(rand::random);

fn key_for(global: &GlobalScope) -> u64 {
    let mut hasher = DefaultHasher::new();
    SESSION_SECRET.hash(&mut hasher);
    global.origin().immutable().hash(&mut hasher);
    hasher.finish()
}

/// Add fingerprinting noise to pixels that `global` is about to read back,
/// if the `privacy_canvas_fingerprint_protection_enabled` pref is on.
/// `origin` is where the snapshot's top-left pixel sits in the canvas.
pub(crate) fn protect_readback(
    global: &GlobalScope,
    snapshot: &mut Snapshot,
    origin: Point2D<u32>,
) {
    if !pref!(privacy_canvas_fingerprint_protection_enabled) {
        return;
    }
    snapshot.add_fingerprint_noise(origin, key_for(global));
}
