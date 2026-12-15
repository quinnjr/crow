/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last clone of a sender, a handle or a test server can close a
// channel or stop a thread, so the tests keep clones clippy calls redundant.
#![allow(clippy::redundant_clone)]

mod cache_storage;
mod client_storage;
mod kv;
mod storage_thread;
mod webstorage;
