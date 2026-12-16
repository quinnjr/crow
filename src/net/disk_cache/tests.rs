/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};

use http::{HeaderValue, header};
use keyring_core::api::{CredentialApi, CredentialStoreApi};
use keyring_core::{Credential, Entry, mock};
use redb::backends::InMemoryBackend;
use redb::{BackendError, Database, StorageBackend};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::*;
use crate::base::id::TEST_PIPELINE_ID;
use crate::net::cookie_jar_crypto::HTTP_CACHE;
use crate::net::http_cache::HttpCache;
use crate::net_traits::blob_url_store::UrlWithBlobClaim;
use crate::net_traits::request::{Referrer, Request, RequestBuilder};
use crate::net_traits::response::{Response, ResponseBody};
use crate::net_traits::{ResourceFetchTiming, ResourceTimingType};
use crate::url::ServoUrl;

const MAX_SIZE: u64 = 10_000;
/// So long that no test sees a timed sync, or a fetch that gives up on the cache.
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

/// The result of `future`, which must not wait for anything that this thread has yet to
/// do. The limit is far above what it takes on a busy machine.
fn in_time<F: Future>(runtime: &Runtime, future: F) -> F::Output {
    runtime
        .block_on(async { timeout(Duration::from_secs(10), future).await })
        .expect("it waited")
}

fn cache_with(
    directory: &Path,
    open: impl Fn() -> Option<Arc<CredentialStore>> + Send + Sync + 'static,
    sync_interval: Duration,
    fetch_wait: Duration,
) -> Arc<DiskCache> {
    DiskCache::with_key(
        directory,
        MAX_SIZE,
        KeySource::Keyring(Box::new(open)),
        sync_interval,
        fetch_wait,
    )
}

/// The cache in `directory`, under `keyring`.
fn cache(directory: &Path, keyring: &Arc<CredentialStore>) -> Arc<DiskCache> {
    let keyring = keyring.clone();
    cache_with(directory, move || Some(keyring.clone()), NEVER, NEVER)
}

fn key(url: &str) -> CacheKey {
    CacheKey::from_url(ServoUrl::parse(url).unwrap())
}

async fn store_at(cache: &Arc<DiskCache>, url: &str) {
    let entry = Arc::new(TokioRwLock::new(vec![]));
    cache.store(cache.evict(key(url)), entry).await;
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

/// A request for `URL`, and a response to it that can be cached.
fn request_and_response() -> (Request, Response) {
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
    (request, response)
}

#[tokio::test]
async fn draining_the_memory_cache_keeps_its_responses_after_a_crash() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (request, response) = request_and_response();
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
        NEVER,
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
    let cache = cache_with(dir.path(), || None, NEVER, NEVER);
    store_one(&cache).await;
    assert!(!has_one(&cache).await);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_cache_in_a_temporary_directory_saves_no_key() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = DiskCache::new(dir.path(), false);
    Arc::get_mut(&mut cache).unwrap().fetch_wait = NEVER;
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

/// Make the next use of the key of the cache in `directory` fail, as if the keyring
/// were locked.
fn lock_keyring(directory: &Path, keyring: &Arc<CredentialStore>) {
    let account = fs::read_to_string(directory.join(DIRECTORY).join("key.id")).unwrap();
    let entry = Entry::new_in_store(keyring, HTTP_CACHE.keyring_service, &account).unwrap();
    let credential: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    credential.set_error(keyring_core::Error::NoStorageAccess("locked".into()));
}

#[tokio::test]
async fn a_cache_whose_key_can_not_be_read_now_is_kept() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    store_one(&cache(dir.path(), &keyring)).await;
    lock_keyring(dir.path(), &keyring);
    // It is off for that session, and back in the next, since nothing was looked up.
    let locked = cache(dir.path(), &keyring);
    store_at(&locked, "https://example.com/other").await;
    assert!(matches!(
        locked.state.lock().await.status,
        Status::Unavailable
    ));
    drop(locked);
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

#[tokio::test]
async fn a_cache_whose_tables_have_other_types_starts_over() {
    use redb::{MultimapTableDefinition, TableDefinition};
    const TABLE: TableDefinition<u64, u64> = TableDefinition::new("ages");
    const MULTIMAP: MultimapTableDefinition<u64, &[u8]> = MultimapTableDefinition::new("ages");
    for is_multimap in [false, true] {
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        store_one(&cache(dir.path(), &keyring)).await;
        fs::remove_file(store_file(dir.path())).unwrap();
        let database = Database::create(store_file(dir.path())).unwrap();
        let transaction = database.begin_write().unwrap();
        if is_multimap {
            transaction.open_multimap_table(MULTIMAP).unwrap();
        } else {
            transaction.open_table(TABLE).unwrap();
        }
        transaction.commit().unwrap();
        drop(database);

        let cache = cache(dir.path(), &keyring);
        store_one(&cache).await;
        assert!(has_one(&cache).await, "multimap: {is_multimap}");
    }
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
    let closed = cache_with(
        dir.path(),
        || panic!("the keyring was opened"),
        NEVER,
        NEVER,
    );
    closed.clear();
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
    let cache = cache_with(dir.path(), || None, NEVER, NEVER);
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

/// Wait until nothing is opening `cache` any more, even if it was closed meanwhile.
async fn opened(cache: &Arc<DiskCache>) {
    loop {
        {
            let state = cache.state.lock().await;
            match state.status {
                Status::Open(_) => return,
                Status::Unavailable if state.lock.is_none() => return,
                _ => {},
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// A cache whose keyring doesn't answer until something is sent to the channel,
/// and that is being opened when this returns, for a fetch that waits `fetch_wait`.
fn cache_waiting_for_its_keyring(
    runtime: &Runtime,
    directory: &Path,
    keyring: &Arc<CredentialStore>,
    fetch_wait: Duration,
) -> (
    Arc<DiskCache>,
    mpsc::Sender<()>,
    tokio::task::JoinHandle<bool>,
) {
    let (entered_sender, entered) = mpsc::channel();
    let (unlock, unlocked) = mpsc::channel();
    let (keyring, unlocked) = (keyring.clone(), Mutex::new(unlocked));
    let cache = cache_with(
        directory,
        move || {
            entered_sender.send(()).unwrap();
            unlocked.lock().unwrap().recv().unwrap();
            Some(keyring.clone())
        },
        NEVER,
        fetch_wait,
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
    let (cache, unlock, has_one_task) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, NEVER);
    cache.clear();
    assert!(!store_file(dir.path()).exists());
    unlock.send(()).unwrap();
    runtime.block_on(has_one_task).unwrap();
    runtime.block_on(opened(&cache));
    assert!(!runtime.block_on(has_one(&cache)));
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
        state.status = Status::Opening {
            since: Instant::now(),
        };
    }
    cache.clear();
    assert!(!store_file(dir.path()).exists());
}

#[test]
fn a_response_evicted_before_a_clear_is_not_stored_after_it() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    let eviction = cache.evict(key(URL));
    cache.clear();
    let entry = Arc::new(TokioRwLock::new(vec![]));
    runtime.block_on(cache.store(eviction, entry));
    assert!(!runtime.block_on(has_one(&cache)));
}

#[test]
fn a_closed_cache_is_saved_while_tasks_still_hold_it() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let closed = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&closed));
    closed.close();
    // It doesn't open again for a task that finishes late, or lose anything to one.
    runtime.block_on(store_at(&closed, "https://example.com/late"));
    assert!(!runtime.block_on(has_one(&closed)));
    drop(closed);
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
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, NEVER);
    closed.close();
    // Whoever waits for the cache goes on at once.
    assert!(!in_time(&runtime, has_one_task).unwrap());
    unlock.send(()).unwrap();
    runtime.block_on(opened(&closed));
    assert!(runtime.block_on(has_one(&cache(dir.path(), &keyring))));
}

/// A keyring that holds secrets back, like one that asks the user to unlock it,
/// until something is sent to `unlocked`.
#[derive(Debug)]
struct PromptingKeyring {
    keyring: Arc<CredentialStore>,
    prompt: Arc<(Mutex<mpsc::Sender<()>>, Mutex<mpsc::Receiver<()>>)>,
}

#[derive(Debug)]
struct PromptingCredential {
    entry: Entry,
    prompt: Arc<(Mutex<mpsc::Sender<()>>, Mutex<mpsc::Receiver<()>>)>,
}

impl CredentialStoreApi for PromptingKeyring {
    fn vendor(&self) -> String {
        "test".into()
    }

    fn id(&self) -> String {
        "prompting".into()
    }

    fn build(
        &self,
        service: &str,
        user: &str,
        modifiers: Option<&HashMap<&str, &str>>,
    ) -> keyring_core::Result<Entry> {
        Ok(Entry::new_with_credential(Arc::new(PromptingCredential {
            entry: self.keyring.build(service, user, modifiers)?,
            prompt: self.prompt.clone(),
        })))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl CredentialApi for PromptingCredential {
    fn set_secret(&self, secret: &[u8]) -> keyring_core::Result<()> {
        self.entry.set_secret(secret)
    }

    fn get_secret(&self) -> keyring_core::Result<Vec<u8>> {
        self.prompt.0.lock().unwrap().send(()).unwrap();
        self.prompt.1.lock().unwrap().recv().unwrap();
        self.entry.get_secret()
    }

    fn delete_credential(&self) -> keyring_core::Result<()> {
        self.entry.delete_credential()
    }

    fn get_credential(&self) -> keyring_core::Result<Option<Arc<Credential>>> {
        Ok(None)
    }

    fn get_specifiers(&self) -> Option<(String, String)> {
        self.entry.get_specifiers()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A cache that has been used before, and is now being opened and waiting for its
/// key until something is sent to the channel.
fn cache_waiting_for_its_key(
    runtime: &Runtime,
    directory: &Path,
) -> (
    Arc<DiskCache>,
    mpsc::Sender<()>,
    tokio::task::JoinHandle<bool>,
) {
    let keyring = mock_keyring();
    runtime.block_on(store_one(&cache(directory, &keyring)));
    let (prompting, prompted) = mpsc::channel();
    let (unlock, unlocked) = mpsc::channel();
    let keyring: Arc<CredentialStore> = Arc::new(PromptingKeyring {
        keyring,
        prompt: Arc::new((Mutex::new(prompting), Mutex::new(unlocked))),
    });
    let cache = cache(directory, &keyring);
    let waiting = cache.clone();
    let has_one = runtime.spawn(async move { has_one(&waiting).await });
    prompted.recv().unwrap();
    (cache, unlock, has_one)
}

#[test]
fn a_panic_while_opening_the_cache_leaves_it_unavailable() {
    let runtime = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (cache, unlock, has_one) = cache_waiting_for_its_key(&runtime, dir.path());
    // The keyring panics without an answer.
    drop(unlock);
    assert!(!runtime.block_on(has_one).unwrap());
    runtime.block_on(opened(&cache));
    assert!(matches!(
        cache.state.blocking_lock().status,
        Status::Unavailable
    ));
    assert!(lock(&cache.directory).is_ok());
}

#[test]
fn closing_a_cache_that_is_waiting_for_its_key_keeps_it_closed() {
    let runtime = runtime();
    let dir = tempfile::tempdir().unwrap();
    let (closed, unlock, task) = cache_waiting_for_its_key(&runtime, dir.path());
    assert!(matches!(
        closed.state.blocking_lock().status,
        Status::Opening { .. }
    ));

    closed.close();
    // Whoever is opening it may still write the key, so another process must wait.
    assert!(lock(&closed.directory).is_err());
    unlock.send(()).unwrap();
    assert!(!runtime.block_on(task).unwrap());
    runtime.block_on(opened(&closed));
    assert!(matches!(
        closed.state.blocking_lock().status,
        Status::Unavailable
    ));
    assert!(lock(&closed.directory).is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn first_uses_at_once_open_the_cache_once() {
    let opened = Arc::new(AtomicUsize::new(0));
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let count = opened.clone();
    let cache = cache_with(
        dir.path(),
        move || {
            count.fetch_add(1, Ordering::SeqCst);
            // Long enough for the other use to start meanwhile.
            std::thread::sleep(Duration::from_millis(100));
            Some(keyring.clone())
        },
        NEVER,
        NEVER,
    );
    let other = "https://example.com/other";
    tokio::join!(store_one(&cache), store_at(&cache, other));
    assert!(has_one(&cache).await);
    assert!(cache.get(key(other)).await.is_some());
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}

#[test]
fn a_fetch_does_not_wait_for_a_keyring_prompt() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let wait = Duration::from_millis(20);
    let (cache, unlock, first) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, wait);
    assert!(!in_time(&runtime, first).unwrap());
    // The next one doesn't wait at all.
    let second = runtime.block_on(async { timeout(Duration::ZERO, has_one(&cache)).await });
    assert!(!second.expect("the second fetch waited"));

    let stored = cache.clone();
    let store = runtime.spawn(async move { store_at(&stored, "https://example.com/stored").await });
    unlock.send(()).unwrap();
    // It went on opening, and what was stored meanwhile is kept.
    in_time(&runtime, store).unwrap();
    assert!(store_has(&cache, "https://example.com/stored"));
}

/// Whether the open `cache` holds a response for `url`.
fn store_has(cache: &DiskCache, url: &str) -> bool {
    match &cache.state.blocking_lock().status {
        Status::Open(store) => store.contains(key(url).as_ref()),
        _ => false,
    }
}

#[test]
fn a_fetch_does_not_wait_for_a_slow_disk() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache_with(
        dir.path(),
        move || Some(keyring.clone()),
        NEVER,
        Duration::ZERO,
    );
    let other = "https://example.com/other";
    runtime.block_on(store_one(&cache));
    runtime.block_on(store_at(&cache, other));
    {
        // As while the cache's file is read or synced.
        let _state = cache.state.blocking_lock();
        assert!(!in_time(&runtime, has_one(&cache)));
    }
    // A cache that is ready is asked without a wait. What the fetch went without may be
    // out of date by now.
    assert!(runtime.block_on(cache.get(key(other))).is_some());
    assert!(!runtime.block_on(has_one(&cache)));
}

#[test]
fn responses_waiting_to_be_stored_take_limited_memory() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock, fetch) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, NEVER);
    // Room for one empty response, which is a byte long.
    let others = runtime
        .block_on(cache.waiting.acquire_many(MAX_WAITING - 1))
        .unwrap();
    let entry = Arc::new(TokioRwLock::new(vec![]));
    let memory = Arc::downgrade(&entry);
    let storing = cache.clone();
    let first = runtime.spawn(async move { storing.store(storing.evict(key(URL)), entry).await });
    in_time(&runtime, async {
        while cache.waiting.available_permits() != 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    // Only what is to be stored is kept, not the response itself.
    assert!(memory.upgrade().is_none());
    // There is no room for this one, so it is discarded at once.
    let second = "https://example.com/second";
    in_time(&runtime, store_at(&cache, second));

    unlock.send(()).unwrap();
    in_time(&runtime, first).unwrap();
    runtime.block_on(fetch).unwrap();
    assert!(!store_has(&cache, second));
    drop(others);
    assert_eq!(cache.waiting.available_permits(), MAX_WAITING as usize);
    runtime.block_on(store_at(&cache, second));
    assert!(store_has(&cache, second));
}

#[test]
fn draining_the_memory_cache_does_not_wait_for_a_keyring_prompt() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock, fetch) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, Duration::ZERO);
    let memory_cache = HttpCache::with_disk_cache(Some(cache.clone()));
    let (request, response) = request_and_response();
    runtime.block_on(memory_cache.store(&request, &response));
    in_time(&runtime, memory_cache.drain_to_disk());
    // It stays in memory, since it was not stored.
    assert_eq!(memory_cache.len(), 1);

    unlock.send(()).unwrap();
    runtime.block_on(fetch).unwrap();
    runtime.block_on(opened(&cache));
    runtime.block_on(memory_cache.drain_to_disk());
    assert_eq!(memory_cache.len(), 0);
}

/// Overwrite the pages of `table` that hold the response stored under `disk_key`,
/// in the cache that was closed. Pages that only lead to it are left alone.
fn damage(directory: &Path, disk_key: &[u8], table: &str) {
    const PAGE: usize = 4096;
    /// How redb marks a page that holds entries.
    const LEAF: u8 = 1;
    let path = store_file(directory);
    let mut file = fs::read(&path).unwrap();
    // The empty response: a nonce, its format, its length and a tag.
    let mut age = disk_key.to_vec();
    age.extend_from_slice(&30_u64.to_le_bytes());
    let holds = |page: &[u8], needle: &[u8]| page.windows(needle.len()).any(|w| w == needle);
    let mut damaged = 0;
    for page in file.chunks_mut(PAGE).skip(1) {
        if page[0] != LEAF {
            continue;
        }
        let page_table = if holds(page, &age) {
            "ages"
        } else if holds(page, disk_key) {
            "entries"
        } else {
            continue;
        };
        if page_table == table {
            // In debug builds, redb checks the type of every page when it opens the
            // file, which would hide what happens when the page is used.
            page[1..].fill(0xff);
            damaged += 1;
        }
    }
    assert_ne!(damaged, 0, "found no page of {table}");
    fs::write(path, file).unwrap();
}

/// Fill several pages of the cache in `directory`, and damage one of `table`.
/// Returns the URL of a response on a damaged page, and of one on another page.
async fn store_and_damage(
    directory: &Path,
    keyring: &Arc<CredentialStore>,
    table: &str,
) -> (String, String) {
    let cache = cache(directory, keyring);
    let mut urls: Vec<_> = (0..200)
        .map(|index| format!("https://example.com/{index}"))
        .collect();
    for url in &urls {
        store_at(&cache, url).await;
    }
    let damaged_key = match &cache.state.lock().await.status {
        Status::Open(store) => {
            // The first and the last in the order of the table are far apart.
            urls.sort_by_key(|url| store.disk_key(url));
            store.disk_key(&urls[199])
        },
        _ => unreachable!("the cache was just used"),
    };
    drop(cache);
    damage(directory, &damaged_key, table);
    (urls.swap_remove(199), urls.swap_remove(0))
}

#[tokio::test]
async fn a_cache_with_a_damaged_index_page_starts_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (_, intact) = store_and_damage(dir.path(), &keyring, "ages").await;
    let cache = cache(dir.path(), &keyring);
    assert!(cache.get(key(&intact)).await.is_none());
    store_one(&cache).await;
    assert!(has_one(&cache).await);
}

#[tokio::test]
async fn reading_a_damaged_page_starts_the_cache_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (damaged, intact) = store_and_damage(dir.path(), &keyring, "entries").await;
    let cache = cache(dir.path(), &keyring);
    // This leaves a change that is not synced when redb panics.
    assert!(cache.get(key(&intact)).await.is_some());
    // In a task, so that a panic doesn't end the test.
    let reading = cache.clone();
    let read = tokio::spawn(async move { reading.get(key(&damaged)).await }).await;
    assert!(read.expect("reading the response panicked").is_none());
    assert!(!store_file(dir.path()).exists());
    assert!(lock(&cache.directory).is_ok());
    store_one(&cache).await;
    assert!(has_one(&cache).await);
}

#[tokio::test]
async fn storing_to_a_damaged_page_starts_the_cache_over() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (damaged, _) = store_and_damage(dir.path(), &keyring, "entries").await;
    let cache = cache(dir.path(), &keyring);
    let storing = cache.clone();
    tokio::spawn(async move { store_at(&storing, &damaged).await })
        .await
        .expect("storing the response panicked");
    assert!(!store_file(dir.path()).exists());
    store_one(&cache).await;
    assert!(has_one(&cache).await);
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

/// What failed may have undone changes that were not synced, such as the removal of
/// responses that were used since, so nothing in the file can be trusted.
#[test]
fn a_cache_that_failed_starts_over() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    for sync in [false, true] {
        runtime.block_on(store_one(&cache));
        fail(&cache);
        if sync {
            runtime.block_on(cache.sync());
        } else {
            assert!(!runtime.block_on(has_one(&cache)));
        }
        assert!(!runtime.block_on(has_one(&cache)), "sync: {sync}");
    }
    runtime.block_on(store_one(&cache));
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

const OTHER: &str = "https://example.com/other";

/// A cache that holds responses for `URL` and `OTHER`, and that is waiting for its
/// keyring after a fetch for `URL` went on without it. It opens when something is sent
/// to the channel.
fn cache_after_a_fetch_gave_up(
    runtime: &Runtime,
    directory: &Path,
    keyring: &Arc<CredentialStore>,
) -> (Arc<DiskCache>, mpsc::Sender<()>) {
    let seeded = cache(directory, keyring);
    runtime.block_on(store_one(&seeded));
    runtime.block_on(store_at(&seeded, OTHER));
    drop(seeded);
    let (cache, unlock, fetch) =
        cache_waiting_for_its_keyring(runtime, directory, keyring, Duration::ZERO);
    assert!(!in_time(runtime, fetch).unwrap());
    (cache, unlock)
}

/// As when a POST can't look up the response that it invalidates.
#[test]
fn a_response_that_could_not_be_invalidated_is_not_used_later() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    let memory_cache = HttpCache::with_disk_cache(Some(cache.clone()));
    let is_cached = |url| {
        runtime.block_on(async {
            memory_cache
                .get_or_guard(key(url))
                .await
                .try_as_mut()
                .is_some()
        })
    };
    assert!(!is_cached(URL));
    unlock.send(()).unwrap();
    runtime.block_on(opened(&cache));
    assert!(!is_cached(URL));
    assert!(is_cached(OTHER));
}

/// As when a POST answers with the `Location` of what it changed.
#[tokio::test]
async fn invalidating_a_related_url_reaches_the_disk() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let cache = cache(dir.path(), &keyring);
    store_one(&cache).await;
    store_at(&cache, OTHER).await;
    let memory_cache = HttpCache::with_disk_cache(Some(cache.clone()));
    let (request, mut response) = request_and_response();
    response
        .headers
        .insert(header::LOCATION, HeaderValue::from_static(OTHER));
    memory_cache
        .invalidate_related_urls(&request, &response, &key(URL))
        .await;
    assert!(cache.get(key(OTHER)).await.is_none());
    assert!(has_one(&cache).await);
}

#[test]
fn a_session_that_never_opened_the_cache_leaves_nothing_out_of_date() {
    let runtime = runtime();
    let dir = tempfile::tempdir().unwrap();
    // While the keyring still waits for the user.
    let keyring = mock_keyring();
    let (cache_waiting, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    cache_waiting.close();
    assert!(!store_file(dir.path()).exists());
    unlock.send(()).unwrap();

    // When the keyring stays locked, and when there is none.
    for locked in [true, false] {
        let seeded = cache(dir.path(), &keyring);
        runtime.block_on(store_one(&seeded));
        drop(seeded);
        let unavailable = if locked {
            lock_keyring(dir.path(), &keyring);
            cache(dir.path(), &keyring)
        } else {
            cache_with(dir.path(), || None, NEVER, NEVER)
        };
        assert!(!runtime.block_on(has_one(&unavailable)));
        unavailable.close();
        let next = cache(dir.path(), &keyring);
        assert!(!runtime.block_on(has_one(&next)), "locked: {locked}");
    }
}

#[test]
fn closing_the_cache_removes_only_what_a_fetch_went_without() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache_opened, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    unlock.send(()).unwrap();
    runtime.block_on(opened(&cache_opened));
    cache_opened.close();
    let next = cache(dir.path(), &keyring);
    assert!(!runtime.block_on(has_one(&next)));
    assert!(runtime.block_on(next.get(key(OTHER))).is_some());
}

#[test]
fn a_cancelled_fetch_leaves_nothing_out_of_date() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    runtime.block_on(store_one(&cache(dir.path(), &keyring)));
    let (cache, unlock, fetch) =
        cache_waiting_for_its_keyring(&runtime, dir.path(), &keyring, NEVER);
    fetch.abort();
    assert!(in_time(&runtime, fetch).unwrap_err().is_cancelled());
    unlock.send(()).unwrap();
    runtime.block_on(opened(&cache));
    assert!(!runtime.block_on(has_one(&cache)));
}

#[test]
fn a_response_evicted_after_a_fetch_gave_up_is_kept() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    let storing = cache.clone();
    let store = runtime.spawn(async move { store_one(&storing).await });
    while cache.waiting.available_permits() == MAX_WAITING as usize {
        std::thread::sleep(Duration::from_millis(1));
    }
    unlock.send(()).unwrap();
    in_time(&runtime, store).unwrap();
    assert!(runtime.block_on(has_one(&cache)));
}

#[test]
fn a_response_evicted_before_a_fetch_gave_up_is_not_stored_after_it() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    let storing = cache.clone();
    let store = runtime.spawn(async move { store_one(&storing).await });
    while cache.waiting.available_permits() == MAX_WAITING as usize {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!in_time(&runtime, has_one(&cache)));
    unlock.send(()).unwrap();
    in_time(&runtime, store).unwrap();
    runtime.block_on(opened(&cache));
    assert!(!runtime.block_on(has_one(&cache)));
}

#[test]
fn too_many_fetches_that_gave_up_clear_the_cache() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let (cache, unlock) = cache_after_a_fetch_gave_up(&runtime, dir.path(), &keyring);
    // More than a megabyte of URLs.
    let padding = "a".repeat(64 * 1024);
    for index in 0..20 {
        let url = format!("https://example.com/{index}/{padding}");
        assert!(in_time(&runtime, cache.get(key(&url))).is_none());
    }
    unlock.send(()).unwrap();
    runtime.block_on(opened(&cache));
    assert!(runtime.block_on(cache.get(key(OTHER))).is_none());
    runtime.block_on(store_at(&cache, OTHER));
    assert!(runtime.block_on(cache.get(key(OTHER))).is_some());
}

#[test]
fn a_fetch_that_gave_up_leaves_the_cache_of_another_process_alone() {
    let runtime = runtime();
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let first = cache(dir.path(), &keyring);
    runtime.block_on(store_one(&first));
    let second = cache(dir.path(), &keyring);
    assert!(!runtime.block_on(has_one(&second)));
    second.close();
    drop(second);
    assert!(store_file(dir.path()).exists());
    drop(first);
    assert!(runtime.block_on(has_one(&cache(dir.path(), &keyring))));
}
