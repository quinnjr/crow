/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::PathBuf;

use crate::base::generic_channel::GenericSender;
use crate::net::cookie_jar_crypto;
use crate::profile_traits::mem::ProfilerChan as MemProfilerChan;
use crate::storage::kv::OpenKeyring;
use crate::storage::{
    CacheStorageThreadFactory, ClientStorageThreadFactory, IndexedDBThreadFactory,
    WebStorageThreadFactory,
};
use crate::storage_traits::StorageThreads;
use crate::storage_traits::cache_storage::CacheStorageThreadHandle;
use crate::storage_traits::client_storage::ClientStorageThreadHandle;
use crate::storage_traits::indexeddb::IndexedDBThreadMsg;
use crate::storage_traits::webstorage_thread::WebStorageThreadMsg;

fn new_storage_thread_group(
    mem_profiler_chan: MemProfilerChan,
    config_dir: Option<PathBuf>,
    temporary_storage: bool,
    open_keyring: OpenKeyring,
    label: &str,
    private: bool,
) -> StorageThreads {
    // Client storage, which holds IndexedDB, in private browsing must not be
    // left in the profile either.
    let client_storage: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(config_dir.clone(), temporary_storage || private);
    // Client storage is removed when the browser exits if it is temporary, or
    // without a configuration directory to keep it in.
    let temporary_client_storage = temporary_storage || private || config_dir.is_none();
    let idb: GenericSender<IndexedDBThreadMsg> = IndexedDBThreadFactory::new(
        mem_profiler_chan.clone(),
        format!("indexedDB-reporter-{label}"),
        open_keyring,
        temporary_client_storage,
    );
    // Local storage in private browsing must not be left in the profile.
    let web_storage_dir = if private { None } else { config_dir.clone() };
    let web_storage: GenericSender<WebStorageThreadMsg> = WebStorageThreadFactory::new(
        web_storage_dir,
        temporary_storage,
        open_keyring,
        mem_profiler_chan,
        format!("storage-reporter-{label}"),
    );
    let cache_storage: CacheStorageThreadHandle =
        CacheStorageThreadFactory::new(config_dir, temporary_storage);

    StorageThreads::new(
        client_storage.into(),
        idb,
        web_storage,
        cache_storage.into(),
    )
}

/// Start the storage threads, and return those for private browsing and those
/// for everything else.
pub fn new_storage_threads(
    mem_profiler_chan: MemProfilerChan,
    config_dir: Option<PathBuf>,
    temporary_storage: bool,
) -> (StorageThreads, StorageThreads) {
    new_storage_threads_with_keyring(
        mem_profiler_chan,
        config_dir,
        temporary_storage,
        cookie_jar_crypto::system_store,
    )
}

/// Like [`new_storage_threads`], with the keyring that holds the keys of stored
/// data, so that tests don't need the operating system's.
pub fn new_storage_threads_with_keyring(
    mem_profiler_chan: MemProfilerChan,
    config_dir: Option<PathBuf>,
    temporary_storage: bool,
    open_keyring: OpenKeyring,
) -> (StorageThreads, StorageThreads) {
    let private_storage_threads = new_storage_thread_group(
        mem_profiler_chan.clone(),
        config_dir.clone(),
        temporary_storage,
        open_keyring,
        "private",
        true,
    );
    let public_storage_threads = new_storage_thread_group(
        mem_profiler_chan,
        config_dir,
        temporary_storage,
        open_keyring,
        "public",
        false,
    );

    (private_storage_threads, public_storage_threads)
}
