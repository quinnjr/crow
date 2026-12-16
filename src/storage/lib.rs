/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod cache_storage;
pub mod client_storage;
mod data_directory;
mod indexeddb;
pub mod kv;
mod storage_thread;
mod webstorage;

pub use cache_storage::CacheStorageThreadFactory;
pub use client_storage::ClientStorageThreadFactory;
pub use data_directory::DataDirectory;
pub(crate) use indexeddb::IndexedDBThreadFactory;
pub use indexeddb::delete_key as delete_indexeddb_key;
pub use storage_thread::{new_storage_threads, new_storage_threads_with_keyring};
pub(crate) use webstorage::WebStorageThreadFactory;
#[doc(hidden)]
pub use webstorage::set_open_wait;
