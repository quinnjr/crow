/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use satellite::base::generic_channel::{self, GenericSend};
use satellite::profile::mem as profile_mem;
use satellite::storage_traits::StorageThreads;
use satellite::storage_traits::cache_storage::CacheStorageThreadMessage;
use satellite::storage_traits::client_storage::ClientStorageThreadMessage;
use satellite::storage_traits::indexeddb::{IndexedDBThreadMsg, SyncOperation};
use satellite::storage_traits::webstorage_thread::WebStorageThreadMsg;

fn shutdown_storage_group(threads: &StorageThreads) {
    let (client_sender, client_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(threads, ClientStorageThreadMessage::Exit(client_sender))
        .expect("failed to send client storage exit");
    client_receiver
        .recv()
        .expect("failed to receive client storage exit ack");

    let (cache_sender, cache_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(threads, CacheStorageThreadMessage::Exit(cache_sender))
        .expect("failed to send cache storage exit");
    cache_receiver
        .recv()
        .expect("failed to receive cache storage exit ack");

    let (idb_sender, idb_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(
        threads,
        IndexedDBThreadMsg::Sync(SyncOperation::Exit(idb_sender)),
    )
    .expect("failed to send indexeddb exit");
    idb_receiver
        .recv()
        .expect("failed to receive indexeddb exit ack");

    let (web_storage_sender, web_storage_receiver) = generic_channel::channel().unwrap();
    GenericSend::send(threads, WebStorageThreadMsg::Exit(web_storage_sender))
        .expect("failed to send web storage exit");
    web_storage_receiver
        .recv()
        .expect("failed to receive web storage exit ack");
}

#[test]
fn test_new_storage_threads_create_independent_groups() {
    let mem_profiler_chan = profile_mem::Profiler::create();
    let (private_storage_threads, public_storage_threads) =
        satellite::storage::new_storage_threads(mem_profiler_chan, None, false);

    shutdown_storage_group(&private_storage_threads);
    shutdown_storage_group(&public_storage_threads);

    // Workaround for https://github.com/servo/servo/issues/32912
    #[cfg(windows)]
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

/// Client storage in private browsing, which holds IndexedDB, is temporary:
/// it is not kept in the profile, and is removed with the storage threads.
#[test]
fn private_client_storage_is_temporary() {
    let config_dir = tempfile::tempdir().unwrap();
    let mem_profiler_chan = profile_mem::Profiler::create();
    let (private_storage_threads, public_storage_threads) = satellite::storage::new_storage_threads(
        mem_profiler_chan,
        Some(config_dir.path().to_path_buf()),
        false,
    );
    let temporary = config_dir.path().join("clientstorage").join("temporary");
    let sessions = || {
        std::fs::read_dir(&temporary)
            .map(|entries| entries.count())
            .unwrap_or(0)
    };
    assert_eq!(sessions(), 1);

    shutdown_storage_group(&private_storage_threads);
    shutdown_storage_group(&public_storage_threads);
    drop(private_storage_threads);
    // The client storage thread removes its directory when it exits.
    for _ in 0..100 {
        if sessions() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(sessions(), 0);
}
