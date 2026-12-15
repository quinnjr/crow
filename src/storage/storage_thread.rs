/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::base::generic_channel::GenericSender;
use crate::net::cookie_jar_crypto;
use crate::profile_traits::mem::ProfilerChan as MemProfilerChan;
use crate::storage::kv::OpenKeyring;
use crate::storage::{
    CacheStorageThreadFactory, ClientStorageThreadFactory, DataDirectory, IndexedDBThreadFactory,
    WebStorageThreadFactory,
};
use crate::storage_traits::StorageThreads;
use crate::storage_traits::cache_storage::CacheStorageThreadHandle;
use crate::storage_traits::client_storage::ClientStorageThreadHandle;
use crate::storage_traits::indexeddb::IndexedDBThreadMsg;
use crate::storage_traits::webstorage_thread::WebStorageThreadMsg;

enum StorageThreadType {
    Public,
    Private,
}

impl StorageThreadType {
    fn label(&self) -> &'static str {
        match self {
            StorageThreadType::Private => "private",
            StorageThreadType::Public => "public",
        }
    }
}

fn new_storage_thread_group(
    storage_thread_type: StorageThreadType,
    storage_directory: &DataDirectory,
    mem_profiler_chan: MemProfilerChan,
    open_keyring: OpenKeyring,
) -> StorageThreads {
    let label = storage_thread_type.label();
    // IndexedDB needs to write to disk even when private storage is activated, so the private
    // `DataDirectory` is passed here when creating a private storage thread group.
    let client_storage: ClientStorageThreadHandle =
        ClientStorageThreadFactory::new(storage_directory);
    let idb: GenericSender<IndexedDBThreadMsg> = IndexedDBThreadFactory::new(
        mem_profiler_chan.clone(),
        format!("indexedDB-reporter-{label}"),
        open_keyring,
        !storage_directory.is_persistent(),
    );

    // Local storage in private browsing must not be left on disk.
    let storage_dir = match storage_thread_type {
        StorageThreadType::Public => Some(storage_directory.path()),
        StorageThreadType::Private => None,
    };
    let web_storage: GenericSender<WebStorageThreadMsg> = WebStorageThreadFactory::new(
        storage_dir,
        storage_directory.is_persistent(),
        open_keyring,
        mem_profiler_chan,
        format!("storage-reporter-{label}"),
    );
    let cache_storage: CacheStorageThreadHandle = CacheStorageThreadFactory::new();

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
    storage_directory: &DataDirectory,
    private_storage_directory: &DataDirectory,
) -> (StorageThreads, StorageThreads) {
    new_storage_threads_with_keyring(
        mem_profiler_chan,
        storage_directory,
        private_storage_directory,
        cookie_jar_crypto::system_store,
    )
}

/// Like [`new_storage_threads`], with the keyring that holds the keys of stored
/// data, so that tests don't need the operating system's.
pub fn new_storage_threads_with_keyring(
    mem_profiler_chan: MemProfilerChan,
    storage_directory: &DataDirectory,
    private_storage_directory: &DataDirectory,
    open_keyring: OpenKeyring,
) -> (StorageThreads, StorageThreads) {
    let private_storage_threads = new_storage_thread_group(
        StorageThreadType::Private,
        private_storage_directory,
        mem_profiler_chan.clone(),
        open_keyring,
    );
    let public_storage_threads = new_storage_thread_group(
        StorageThreadType::Public,
        storage_directory,
        mem_profiler_chan,
        open_keyring,
    );

    (private_storage_threads, public_storage_threads)
}
