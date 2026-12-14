/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc;

use http::{HeaderValue, header};
use keyring_core::{Entry, mock};
use redb::backends::InMemoryBackend;
use redb::{BackendError, Database, StorageBackend};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::*;
use crate::base::id::TEST_PIPELINE_ID;
use crate::net::cookie_jar_crypto::HTTP_CACHE;
use crate::net::http_cache::HttpCache;
use crate::net_traits::blob_url_store::UrlWithBlobClaim;
use crate::net_traits::request::{Referrer, RequestBuilder};
use crate::net_traits::response::{Response, ResponseBody};
use crate::net_traits::{ResourceFetchTiming, ResourceTimingType};
use crate::url::ServoUrl;

const MAX_SIZE: u64 = 10_000;
/// So long that no test sees a timed sync.
const NEVER: Duration = Duration::from_secs(3600);
const URL: &str = "https://example.com/";

fn mock_keyring() -> Arc<CredentialStore> {
    mock::Store::new().unwrap()
}

fn runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

fn cache_with(
    directory: &Path,
    open: impl Fn() -> Option<Arc<CredentialStore>> + Send + Sync + 'static,
    sync_interval: Duration,
) -> Arc<DiskCache> {
    DiskCache::with_key(
        directory,
        MAX_SIZE,
        KeySource::Keyring(Box::new(open)),
        sync_interval,
    )
}

/// The cache in `directory`, under `keyring`.
fn cache(directory: &Path, keyring: &Arc<CredentialStore>) -> Arc<DiskCache> {
    let keyring = keyring.clone();
    cache_with(directory, move || Some(keyring.clone()), NEVER)
}

fn key(url: &str) -> CacheKey {
    CacheKey::from_url(ServoUrl::parse(url).unwrap())
}

async fn store_at(cache: &Arc<DiskCache>, url: &str) {
    let entry = Arc::new(TokioRwLock::new(vec![]));
    cache.store(key(url), entry, cache.generation()).await;
}

async fn store_one(cache: &Arc<DiskCache>) {
    store_at(cache, URL).await;
}

async fn has_one(cache: &Arc<DiskCache>) -> bool {
    cache.get(key(URL)).await.is_some()
}

fn store_file(directory: &Path) -> PathBuf {
    directory.join(DIRECTORY).join(STORE_FILE)
}

/// What a crash would leave of the cache in `directory` now.
fn crash(directory: &Path) -> TempDir {
    let copy = tempfile::tempdir().unwrap();
    fs::create_dir(copy.path().join(DIRECTORY)).unwrap();
    for file in fs::read_dir(directory.join(DIRECTORY)).unwrap() {
        let file = file.unwrap();
        fs::copy(
            file.path(),
            copy.path().join(DIRECTORY).join(file.file_name()),
        )
        .unwrap();
    }
    copy
}

#[tokio::test]
async fn the_cache_lasts_across_sessions() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    let cache = cache(dir.path(), &keyring);
    assert!(has_one(&cache).await);
    assert!(!has_one(&cache).await);
}

#[tokio::test]
async fn draining_the_memory_cache_keeps_its_responses_after_a_crash() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let url = ServoUrl::parse(URL).unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .build();
    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url, timing);
    response.headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("max-age=36000"),
    );
    *response.body.lock() = ResponseBody::Done(b"the body".to_vec());

    let memory_cache = HttpCache::with_disk_cache(Some(cache(dir.path(), &keyring)));
    memory_cache.store(&request, &response).await;
    memory_cache.drain_to_disk().await;

    let copy = crash(dir.path());
    let restored = HttpCache::with_disk_cache(Some(cache(copy.path(), &keyring)));
    assert!(restored.get_or_guard(key(URL)).await.try_as_mut().is_some());
    let restored = restored
        .construct_response(&request, &mut None)
        .await
        .unwrap();
    assert_eq!(
        *restored.body.lock(),
        ResponseBody::Done(b"the body".to_vec())
    );
    assert_eq!(restored.headers[header::CACHE_CONTROL], "max-age=36000");
}

#[tokio::test]
async fn changes_are_synced_when_the_cache_is_idle() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache_keyring = keyring.clone();
    let idle = cache_with(
        dir.path(),
        move || Some(cache_keyring.clone()),
        Duration::from_millis(20),
    );
    store_one(&idle).await;
    let synced = async {
        loop {
            if let Status::Open(store) = &idle.state.lock().await.status &&
                !store.is_unsynced()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), synced)
        .await
        .expect("the cache was not synced");
    let copy = crash(dir.path());
    assert!(has_one(&cache(copy.path(), &keyring)).await);
}

#[tokio::test]
async fn a_scheduled_sync_does_not_keep_the_cache() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    store_one(&cache).await;
    assert!(cache.state.lock().await.sync_scheduled);
    let weak = Arc::downgrade(&cache);
    drop(cache);
    assert!(weak.upgrade().is_none());
}

#[tokio::test]
async fn the_cache_is_opened_when_first_used() {
    let opened = Arc::new(AtomicUsize::new(0));
    let dir = tempfile::tempdir().unwrap();
    let (keyring, count) = (mock_keyring(), opened.clone());
    let cache = cache_with(
        dir.path(),
        move || {
            count.fetch_add(1, Ordering::SeqCst);
            Some(keyring.clone())
        },
        NEVER,
    );
    assert_eq!(opened.load(Ordering::SeqCst), 0);
    store_one(&cache).await;
    assert!(has_one(&cache).await);
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn there_is_no_cache_without_a_keyring() {
    let dir = tempfile::tempdir().unwrap();
    let cache = cache_with(dir.path(), || None, NEVER);
    store_one(&cache).await;
    assert!(!has_one(&cache).await);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_cache_in_a_temporary_directory_saves_no_key() {
    let dir = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(dir.path(), false);
    store_one(&cache).await;
    assert!(has_one(&cache).await);
    assert!(store_file(dir.path()).exists());
    assert!(!dir.path().join(DIRECTORY).join("key.pq").exists());
}

#[tokio::test]
async fn a_cache_whose_key_is_gone_starts_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    // As after the directory moved to a machine without its keyring entry.
    let cache = cache(dir.path(), &mock_keyring());
    assert!(!has_one(&cache).await);
    store_one(&cache).await;
    assert!(has_one(&cache).await);
}

#[tokio::test]
async fn a_cache_whose_key_can_not_be_read_now_is_kept() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    let account = fs::read_to_string(dir.path().join(DIRECTORY).join("key.id")).unwrap();
    let entry = Entry::new_in_store(&keyring, HTTP_CACHE.keyring_service, &account).unwrap();
    let credential: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    credential.set_error(keyring_core::Error::NoStorageAccess("locked".into()));

    // It is off for that session, and back in the next.
    let locked = cache(dir.path(), &keyring);
    assert!(!has_one(&locked).await);
    assert!(!has_one(&locked).await);
    assert!(has_one(&cache(dir.path(), &keyring)).await);
}

#[tokio::test]
async fn a_corrupt_cache_starts_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    fs::write(store_file(dir.path()), b"not a database").unwrap();
    let cache = cache(dir.path(), &keyring);
    assert!(!has_one(&cache).await);
    store_one(&cache).await;
    assert!(has_one(&cache).await);
}

#[test]
fn a_cache_open_elsewhere_is_left_alone() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let first = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&first));
    let second = cache(dir.path(), &keyring);
    second.clear();
    assert!(!runtime.block_on(has_one(&second)));
    second.clear();
    assert!(runtime.block_on(has_one(&first)));
}

#[test]
fn clear_empties_the_cache() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&cache));
    cache.clear();
    assert!(!runtime.block_on(has_one(&cache)));
    runtime.block_on(store_one(&cache));
    assert!(runtime.block_on(has_one(&cache)));
}

#[test]
fn clear_does_not_open_the_keyring() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    cache_with(dir.path(), || panic!("the keyring was opened"), NEVER).clear();
    assert!(!store_file(dir.path()).exists());
    // The key is still good for what is stored next.
    let cache = cache(dir.path(), &keyring);
    assert!(!runtime.block_on(has_one(&cache)));
    runtime.block_on(store_one(&cache));
    assert!(runtime.block_on(has_one(&cache)));
}

#[test]
fn clear_removes_a_cache_whose_keyring_is_unavailable() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let cache = cache_with(dir.path(), || None, NEVER);
    assert!(!runtime.block_on(has_one(&cache)));
    cache.clear();
    assert!(!store_file(dir.path()).exists());
}

#[test]
fn clear_creates_nothing_without_a_cache() {
    let dir = tempfile::tempdir().unwrap();
    cache(dir.path(), &mock_keyring()).clear();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// A cache whose keyring doesn't answer until something is sent to the channel,
/// and that is being opened when this returns.
fn cache_waiting_for_its_keyring(
    runtime: &Runtime,
    directory: &Path,
    keyring: &Arc<CredentialStore>,
) -> (
    Arc<DiskCache>,
    mpsc::Sender<()>,
    tokio::task::JoinHandle<bool>,
) {
    let (entered_sender, entered) = mpsc::channel();
    let (unlock, unlocked) = mpsc::channel();
    let (keyring, unlocked) = (keyring.clone(), std::sync::Mutex::new(unlocked));
    let cache = cache_with(
        directory,
        move || {
            entered_sender.send(()).unwrap();
            unlocked.lock().unwrap().recv().unwrap();
            Some(keyring.clone())
        },
        NEVER,
    );
    let waiting = cache.clone();
    let has_one = runtime.spawn(async move { has_one(&waiting).await });
    entered.recv().unwrap();
    (cache, unlock, has_one)
}

#[test]
fn clear_does_not_wait_for_a_keyring_prompt() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let (cache, unlock, has_one) = cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring);
    cache.clear();
    assert!(!store_file(dir.path()).exists());
    unlock.send(()).unwrap();
    assert!(!runtime.block_on(has_one).unwrap());
}

#[test]
fn clear_empties_a_cache_that_is_waiting_for_its_key() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let cache = cache(dir.path(), &keyring);
    {
        let mut state = cache.state.blocking_lock();
        state.lock = Some(lock(&cache.directory).unwrap());
        state.status = Status::Opening;
    }
    cache.clear();
    assert!(!store_file(dir.path()).exists());
}

#[test]
fn a_response_evicted_before_a_clear_is_not_stored_after_it() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    let generation = cache.generation();
    cache.clear();
    let entry = Arc::new(TokioRwLock::new(vec![]));
    runtime.block_on(cache.store(key(URL), entry, generation));
    assert!(!runtime.block_on(has_one(&cache)));
}

#[test]
fn a_closed_cache_is_saved_while_tasks_still_hold_it() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let closed = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&closed));
    closed.close();
    // It doesn't open again for a task that finishes late.
    runtime.block_on(store_at(&closed, "https://example.com/late"));
    let next = cache(dir.path(), &keyring);
    assert!(runtime.block_on(has_one(&next)));
    assert!(
        runtime
            .block_on(next.get(key("https://example.com/late")))
            .is_none()
    );
}

#[test]
fn close_does_not_wait_for_a_keyring_prompt() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let (closed, unlock, has_one_task) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring);
    closed.close();
    unlock.send(()).unwrap();
    assert!(!runtime.block_on(has_one_task).unwrap());
    assert!(runtime.block_on(has_one(&cache(dir.path(), &keyring))));
}

#[derive(Debug)]
struct FailingBackend {
    storage: InMemoryBackend,
    failing: Arc<AtomicBool>,
}

impl FailingBackend {
    fn check(&self) -> Result<(), BackendError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(BackendError::Io(io::ErrorKind::StorageFull.into()));
        }
        Ok(())
    }
}

impl StorageBackend for FailingBackend {
    fn len(&self) -> Result<u64, BackendError> {
        self.storage.len()
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        self.storage.read(offset, out)
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.check()?;
        self.storage.set_len(len)
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        self.check()?;
        self.storage.sync_data()
    }

    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.check()?;
        self.storage.write(offset, data)
    }
}

/// Make the open `cache` fail as redb does after the disk was full.
fn fail(cache: &DiskCache) {
    let failing = Arc::new(AtomicBool::new(false));
    let database = Database::builder()
        .create_with_backend(FailingBackend {
            storage: InMemoryBackend::new(),
            failing: failing.clone(),
        })
        .unwrap();
    let mut store = CacheStore::new(database, &key::random(), MAX_SIZE).unwrap();
    store.put(URL, b"").unwrap();
    failing.store(true, Ordering::SeqCst);
    store.sync().unwrap_err();
    cache.state.blocking_lock().status = Status::Open(Box::new(store));
}

#[test]
fn a_cache_that_failed_is_opened_again() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&cache));
    fail(&cache);
    assert!(!runtime.block_on(has_one(&cache)));
    assert!(runtime.block_on(has_one(&cache)));
}

#[test]
fn a_cache_that_failed_to_sync_is_opened_again() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&cache));
    fail(&cache);
    runtime.block_on(cache.sync());
    assert!(runtime.block_on(has_one(&cache)));
}

#[test]
fn clear_removes_a_cache_that_failed() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&cache));
    fail(&cache);
    cache.clear();
    assert!(!store_file(dir.path()).exists());
    assert!(!runtime.block_on(has_one(&cache)));
    runtime.block_on(store_one(&cache));
    assert!(runtime.block_on(has_one(&cache)));
}

#[tokio::test]
async fn deleting_the_key_makes_the_cache_start_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    delete_key(&keyring, dir.path()).unwrap();
    assert!(!has_one(&cache(dir.path(), &keyring)).await);
}
