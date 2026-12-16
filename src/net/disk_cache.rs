/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The HTTP disk cache: responses that the memory cache evicts are kept here,
//! encrypted, and move back to the memory cache when they are next used.
//!
//! It is in the `http-cache` directory of the engine's cache directory, which
//! holds the cache in `cache.redb` (see [`store`]), its data key in `key.id` and
//! `key.pq` (see [`key`]), under a key of its own in the operating system's
//! credential store, and a `lock` that one process at a time holds. Without a
//! credential store there is no disk cache. In a temporary cache directory, the
//! data key is never saved, and no credential store is needed.
//!
//! The cache is opened when it is first used, not at startup, because the
//! credential store may have to wait for the user.

mod key;
mod store;

use std::fs::{self, File};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use keyring_core::CredentialStore;
use log::{debug, error, warn};
use parking_lot::Mutex;
use rustc_hash::{FxHashMap, FxHashSet};
use satellite_macros::MallocSizeOf;
use tokio::sync::{
    Mutex as TokioMutex, MutexGuard as TokioMutexGuard, Notify, RwLock as TokioRwLock, Semaphore,
};
use tokio::time::timeout;

use self::key::DataKey;
use self::store::CacheStore;
use crate::config::pref;
use crate::net::cookie_jar_crypto::{JarCryptoError, system_store};
use crate::net::http_cache::{CacheEntry, CacheKey, CachedResource};

const DIRECTORY: &str = "http-cache";
const STORE_FILE: &str = "cache.redb";
const LOCK_FILE: &str = "lock";

/// How long changes may go without being synced to the disk. A crash loses at
/// most these, which is harmless for a cache, and syncing each one would cost a
/// disk flush for every response.
const SYNC_INTERVAL: Duration = Duration::from_secs(10);

/// How long a fetch may wait for the disk cache before it goes on without it. It
/// has to wait that long only when the credential store is waiting for the user,
/// or when something is slow to answer.
const FETCH_WAIT: Duration = Duration::from_millis(250);

/// How many bytes of evicted responses may wait to be stored. Without a limit, they
/// would pile up in memory for as long as the credential store waits for the user.
const MAX_WAITING: u32 = 16 * 1024 * 1024;

/// How many bytes of keys are remembered of responses that are out of date on the disk.
/// With more, everything there counts as out of date.
const MAX_STALE: usize = 1024 * 1024;

/// Opens the credential store, if there is one.
type OpenKeyring = Box<dyn Fn() -> Option<Arc<CredentialStore>> + Send + Sync>;

enum KeySource {
    /// The data key is kept beside the cache, sealed to a key in the credential
    /// store.
    Keyring(OpenKeyring),
    /// The data key is never saved, for a temporary cache directory.
    Session(DataKey),
}

enum Status {
    /// Not open. It is opened when it is next used.
    Closed,
    /// A blocking task, the opener, is loading the data key, which may be waiting for
    /// the user to unlock the credential store. The file is not open yet.
    Opening { since: Instant },
    /// Boxed, because the store is large and the other states are small.
    Open(Box<CacheStore>),
    /// It could not be opened, or the engine is shutting down. It stays closed for
    /// the rest of the session.
    Unavailable,
}

/// The state of the cache, behind a mutex, which is what keeps these true:
///
/// - The mutex is held for everything that uses the file, such as opening, changing,
///   syncing or removing it, so it may be held for as long as the disk takes. It is
///   never held while waiting for the credential store, so clearing and closing the
///   cache don't wait for the user. A fetch waits for the mutex, as for the cache to
///   be opened, no longer than [`FETCH_WAIT`].
/// - `Closed` becomes `Opening`, and only the opener ends that, with `Open` or
///   `Unavailable`, unless the cache is closed meanwhile. The opener checks for that
///   whenever it takes the mutex. `Open` becomes `Closed` when the store fails.
///   Nothing leaves `Unavailable`.
/// - Whoever ends `Opening` then wakes those who wait on `status_changed`.
/// - `lock` is the opener's, from when it first needs the directory until it is done,
///   even if the cache is closed meanwhile, and then belongs to `Open`. Without it,
///   the directory may be another process's, and nothing in it may be changed.
/// - Whoever uses an open store first removes what [`Records`] says is out of date. A
///   store that fails is removed: what failed may have undone changes that were not
///   synced, such as the removal of responses that were used since.
/// - The mutex of the [`Records`] may be taken while this one is held, but not the other
///   way round, and is never held for long.
struct State {
    status: Status,
    /// It must be released after the store is closed, so it comes after `status`,
    /// which is dropped first.
    lock: Option<File>,
    /// Whether a task is waiting to sync the store.
    sync_scheduled: bool,
}

/// What has to happen to the file once it can be used, so that it never answers with a
/// response older than one that was fetched, or invalidated, since. It is apart from
/// [`State`] because fetches and evictions can't wait for that.
#[derive(Default)]
struct Records {
    /// The number of the latest eviction of each key that is yet to be stored. A lookup
    /// removes it, because what the fetch finds elsewhere is newer.
    evicted: FxHashMap<CacheKey, u64>,
    evictions: u64,
    /// The keys of responses that are out of date if they are on the disk: those that
    /// lookups went without, for whatever reason, or that were invalidated.
    stale: FxHashSet<CacheKey>,
    /// The bytes of `stale`, at most [`MAX_STALE`].
    stale_size: usize,
    /// Whether everything on the disk is out of date.
    all_stale: bool,
    /// Whether the session is over, so that what is on the disk stays as it is.
    closed: bool,
}

impl Records {
    fn mark_stale(&mut self, key: CacheKey) {
        if self.closed || self.all_stale || self.stale.contains(&key) {
            return;
        }
        self.stale_size += size_of::<CacheKey>() + key.as_ref().len();
        if self.stale_size > MAX_STALE {
            self.mark_all_stale();
        } else {
            self.stale.insert(key);
        }
    }

    fn mark_all_stale(&mut self) {
        self.take_stale();
        self.all_stale = true;
    }

    /// Forget what is out of date, because it is being removed. Returns the keys, and
    /// whether everything is.
    fn take_stale(&mut self) -> (FxHashSet<CacheKey>, bool) {
        self.stale_size = 0;
        (
            std::mem::take(&mut self.stale),
            std::mem::take(&mut self.all_stale),
        )
    }
}

/// A lookup. Unless the disk cache `answered` it, a response for `key` there is out of
/// date from when this is dropped, even if that is because the fetch was cancelled.
struct Lookup {
    records: Arc<Mutex<Records>>,
    key: CacheKey,
    answered: bool,
}

impl Drop for Lookup {
    fn drop(&mut self) {
        if !self.answered {
            self.records.lock().mark_stale(self.key.clone());
        }
    }
}

/// An eviction from the memory cache that is yet to be stored. It is no longer current
/// once its key is looked up or evicted again, or the cache is cleared.
pub(crate) struct Eviction {
    records: Arc<Mutex<Records>>,
    key: CacheKey,
    number: u64,
}

impl Eviction {
    fn is_current(&self) -> bool {
        self.records.lock().evicted.get(&self.key) == Some(&self.number)
    }
}

impl Drop for Eviction {
    fn drop(&mut self) {
        let mut records = self.records.lock();
        if records.evicted.get(&self.key) == Some(&self.number) {
            records.evicted.remove(&self.key);
        }
    }
}

/// The disk cache. There is none for private browsing, which writes nothing to
/// the disk.
#[derive(MallocSizeOf)]
pub struct DiskCache {
    directory: PathBuf,
    max_size: u64,
    #[ignore_malloc_size_of = "A key or a function"]
    key: KeySource,
    #[ignore_malloc_size_of = "Holds an index of hashes, and redb's own cache"]
    state: TokioMutex<State>,
    /// Notified when the cache is no longer being opened.
    #[ignore_malloc_size_of = "Holds nothing"]
    status_changed: Arc<Notify>,
    /// How many more bytes may wait to be stored. See [`MAX_WAITING`].
    #[ignore_malloc_size_of = "Holds nothing"]
    waiting: Semaphore,
    #[ignore_malloc_size_of = "Holds at most MAX_STALE, and what is evicted"]
    records: Arc<Mutex<Records>>,
    #[ignore_malloc_size_of = "Holds nothing"]
    sync_interval: Duration,
    #[ignore_malloc_size_of = "Holds nothing"]
    fetch_wait: Duration,
}

impl DiskCache {
    /// The disk cache in the engine's `cache_directory`. Unless that directory
    /// `is_persistent`, its key is only kept in memory.
    pub(crate) fn new(cache_directory: &Path, is_persistent: bool) -> Arc<DiskCache> {
        let key = if is_persistent {
            KeySource::Keyring(Box::new(system_store))
        } else {
            KeySource::Session(key::random())
        };
        Self::with_key(
            cache_directory,
            pref!(network_http_disk_cache_size),
            key,
            SYNC_INTERVAL,
            FETCH_WAIT,
        )
    }

    fn with_key(
        cache_directory: &Path,
        max_size: u64,
        key: KeySource,
        sync_interval: Duration,
        fetch_wait: Duration,
    ) -> Arc<DiskCache> {
        Arc::new(Self {
            directory: cache_directory.join(DIRECTORY),
            max_size,
            key,
            state: TokioMutex::new(State {
                status: Status::Closed,
                lock: None,
                sync_scheduled: false,
            }),
            status_changed: Arc::default(),
            waiting: Semaphore::new(MAX_WAITING as usize),
            records: Arc::default(),
            sync_interval,
            fetch_wait,
        })
    }

    /// Announce that the response for `key` leaves the memory cache, to store it with
    /// [`DiskCache::store`]. Call this before a lookup can miss it there.
    pub(crate) fn evict(&self, key: CacheKey) -> Eviction {
        let mut records = self.records.lock();
        records.evictions += 1;
        let number = records.evictions;
        records.evicted.insert(key.clone(), number);
        Eviction {
            records: self.records.clone(),
            key,
            number,
        }
    }

    /// Never answer with the response for `key` that is on the disk, or about to be
    /// stored there, because it was invalidated.
    pub(crate) fn invalidate(&self, key: CacheKey) {
        let mut records = self.records.lock();
        records.evicted.remove(&key);
        records.mark_stale(key);
    }

    /// Lock the state once the cache is open or unavailable, and open it if it is
    /// closed. This may wait for the user. Opening goes on if this is cancelled.
    async fn opened(self: &Arc<Self>) -> TokioMutexGuard<'_, State> {
        loop {
            let mut state = self.state.lock().await;
            // This is notified of changes from now on, and there can be none until the
            // state is unlocked.
            let changed = self.status_changed.notified();
            match state.status {
                Status::Open(_) | Status::Unavailable => return state,
                Status::Opening { .. } => {},
                Status::Closed => {
                    state.status = Status::Opening {
                        since: Instant::now(),
                    };
                    let cache = self.clone();
                    tokio::task::spawn_blocking(move || {
                        let status_changed = cache.status_changed.clone();
                        cache.open();
                        // So that whoever waited can drop the cache to close it.
                        drop(cache);
                        status_changed.notify_waiters();
                    });
                },
            }
            drop(state);
            changed.await;
        }
    }

    /// The opener (see [`State`]). It leaves the cache open or unavailable.
    fn open(&self) {
        let key = catch_unwind(AssertUnwindSafe(|| self.lock_and_load_key()))
            .unwrap_or_else(|_| Err("loading its key panicked".into()));
        let mut state = self.state.blocking_lock();
        if matches!(state.status, Status::Opening { .. }) {
            let store =
                key.and_then(|key| self.open_store(&key).map_err(|error| error.to_string()));
            state.status = match store {
                Ok(store) => Status::Open(Box::new(store)),
                Err(error) => {
                    warn!("There is no disk cache this session: {error}");
                    Status::Unavailable
                },
            };
        }
        if !matches!(state.status, Status::Open(_)) {
            state.lock = None;
        }
    }

    /// Take the lock of the cache, and load its data key. This blocks, possibly until
    /// the user unlocks the credential store.
    fn lock_and_load_key(&self) -> Result<DataKey, String> {
        let keyring = match &self.key {
            KeySource::Keyring(open) => Some(open().ok_or("there is no keyring")?),
            KeySource::Session(_) => None,
        };
        {
            let mut state = self.state.blocking_lock();
            if !matches!(state.status, Status::Opening { .. }) {
                return Err("it was closed".into());
            }
            let lock = key::create_private_dir(&self.directory)
                .and_then(|_| lock(&self.directory))
                .map_err(|error| error.to_string())?;
            state.lock = Some(lock);
        }
        self.data_key(keyring.as_ref())
            .map_err(|error| format!("its key can't be loaded: {error:?}"))
    }

    /// The data key of the cache, creating one if there is none, or if the one
    /// there can never be read again. If it may be readable later, as when the
    /// keyring is locked, this fails and leaves the cache alone.
    fn data_key(&self, keyring: Option<&Arc<CredentialStore>>) -> Result<DataKey, JarCryptoError> {
        if let KeySource::Session(key) = &self.key {
            return Ok(key.clone());
        }
        let keyring = keyring.ok_or(JarCryptoError::NoKeyring)?;
        match key::load(keyring, &self.directory) {
            Ok(Some(key)) => return Ok(key),
            Ok(None) => {},
            Err(error) if error.is_transient() => return Err(error),
            Err(error) => {
                warn!("Starting the disk cache over, because its key can't be read: {error:?}");
                key::discard(keyring, &self.directory);
            },
        }
        // What is stored was encrypted under another key, so it can't be read.
        {
            let _state = self.state.blocking_lock();
            self.remove_store();
        }
        key::create(keyring, &self.directory)
    }

    /// Open the cache's file. One that can never be read again is removed, and a
    /// new one started: what it held can be fetched again.
    fn open_store(&self, key: &DataKey) -> Result<CacheStore, redb::Error> {
        let open = || {
            let database = CacheStore::open_database(&self.directory.join(STORE_FILE))?;
            CacheStore::new(database, key, self.max_size)
        };
        match catch_damage(open) {
            Err(error) if is_permanent(&error) => {
                warn!("Starting the disk cache over, because it can't be read: {error}");
                self.remove_store();
                catch_damage(open)
            },
            result => result,
        }
    }

    /// Remove the cache's file. It must not be open, and the lock must be held.
    fn remove_store(&self) {
        let store = self.directory.join(STORE_FILE);
        match fs::remove_file(&store) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                error!("Could not remove {}: {error}", store.display());
                self.records.lock().mark_all_stale();
            },
            _ => {
                self.records.lock().take_stale();
            },
        }
    }

    /// Remove the file of a cache that isn't open, without its key, unless another
    /// process has it open.
    fn remove_closed_store(&self, state: &State) {
        // The opener may hold the lock.
        if state.lock.is_some() {
            self.remove_store();
            return;
        }
        match lock(&self.directory) {
            Ok(_lock) => self.remove_store(),
            // There is no cache yet.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {},
            Err(error) => {
                error!("Could not remove what is in the disk cache: {error}");
                self.records.lock().mark_all_stale();
            },
        }
    }

    /// Run `action` on the cache if it is open, and have what it changed synced
    /// later. Returns `None` if it isn't open, or if the action fails.
    fn with_store<R>(
        self: &Arc<Self>,
        state: &mut State,
        action: impl FnOnce(&mut CacheStore) -> Result<R, redb::Error>,
    ) -> Option<R> {
        let result = self.run(state, action)?;
        if let Status::Open(store) = &state.status &&
            store.is_unsynced() &&
            !state.sync_scheduled
        {
            state.sync_scheduled = true;
            self.schedule_sync();
        }
        Some(result)
    }

    /// Remove what is out of date from the cache, and then run `action` on it. Returns
    /// `None` if the cache isn't open, or if this fails. Once redb has had an I/O error
    /// it refuses everything until it is reopened, so a failure closes the cache and
    /// removes it (see [`State`]), and the next use starts a new one.
    fn run<R>(
        &self,
        state: &mut State,
        action: impl FnOnce(&mut CacheStore) -> Result<R, redb::Error>,
    ) -> Option<R> {
        let store = match std::mem::replace(&mut state.status, Status::Closed) {
            Status::Open(store) => store,
            status => {
                state.status = status;
                return None;
            },
        };
        let result = catch_damage(move || {
            let mut store = store;
            let (stale, all_stale) = self.records.lock().take_stale();
            if all_stale {
                store.clear()?;
            } else {
                store.remove(stale.iter().map(CacheKey::as_ref))?;
            }
            let result = action(&mut store)?;
            Ok((store, result))
        });
        match result {
            Ok((store, result)) => {
                state.status = Status::Open(store);
                Some(result)
            },
            Err(error) => {
                error!("Starting the disk cache over, because it failed: {error}");
                self.remove_store();
                state.lock = None;
                None
            },
        }
    }

    /// Sync and close the cache, for the rest of the session.
    fn shut(&self, state: &mut State) {
        // Fetches that go without the cache from now on are not part of the session.
        self.records.lock().closed = true;
        self.run(state, CacheStore::sync);
        // If the cache is being opened, the lock is left to the opener.
        if let Status::Open(store) = std::mem::replace(&mut state.status, Status::Unavailable) {
            if let Err(error) = catch_damage(move || {
                drop(store);
                Ok(())
            }) {
                error!("Removing the disk cache, because it could not be closed: {error}");
                self.remove_store();
            }
            state.lock = None;
        }
        // The cache was never opened, or not since it failed.
        let is_stale = {
            let records = self.records.lock();
            records.all_stale || !records.stale.is_empty()
        };
        if is_stale {
            self.remove_closed_store(state);
        }
    }

    /// Sync the cache after a while, unless it is dropped first.
    fn schedule_sync(self: &Arc<Self>) {
        let (cache, interval) = (Arc::downgrade(self), self.sync_interval);
        tokio::spawn(async move {
            tokio::time::sleep(interval).await;
            if let Some(cache) = cache.upgrade() {
                cache.sync().await;
            }
        });
    }

    /// Write the changes made so far to the disk.
    pub(crate) async fn sync(self: &Arc<Self>) {
        let cache = self.clone();
        let synced = tokio::task::spawn_blocking(move || {
            let mut state = cache.state.blocking_lock();
            state.sync_scheduled = false;
            cache.run(&mut state, CacheStore::sync);
        });
        if let Err(error) = synced.await {
            error!("Syncing the disk cache failed: {error}");
        }
    }

    /// Take the response for `key` out of the disk cache, if it is there. If the cache
    /// takes long to answer, as when the credential store is waiting for the user, the
    /// fetch goes on without it.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn get(
        self: &Arc<Self>,
        key: CacheKey,
    ) -> Option<Arc<TokioRwLock<Vec<CachedResource>>>> {
        // A response that is yet to be stored is not looked for, so it must not turn up
        // later.
        self.records.lock().evicted.remove(&key);
        let mut lookup = Lookup {
            records: self.records.clone(),
            key,
            answered: false,
        };
        // Another fetch has waited already.
        if let Ok(state) = self.state.try_lock() &&
            let Status::Opening { since } = state.status &&
            since.elapsed() >= self.fetch_wait
        {
            return None;
        }
        // Only the waiting can time out: what is taken out of the cache is not lost.
        let mut state = timeout(self.fetch_wait, self.opened()).await.ok()?;
        let bytes = self.with_store(&mut state, |store| {
            let _span = crate::profile_traits::trace_span!("query disk cache").entered();
            store.take(lookup.key.as_ref())
        })?;
        lookup.answered = true;
        let bytes = bytes?;
        drop(state);
        let _span = crate::profile_traits::trace_span!("deserialize cache request").entered();
        let Ok(value) = postcard::from_bytes(&bytes) else {
            error!("Could not deserialize cached resource");
            return None;
        };
        Some(Arc::new(TokioRwLock::new(value)))
    }

    /// Store the complete responses of an evicted `entry` in the disk cache, if the
    /// `eviction` is still current by then. They are discarded if too many others are
    /// waiting to be stored.
    #[satellite_macros::instrument(skip(self, eviction, entry))]
    pub(crate) async fn store(self: &Arc<Self>, eviction: Eviction, entry: CacheEntry) {
        let Some(data) = serialize(&entry).await else {
            return;
        };
        // This may wait for the user, so don't keep the response in memory twice.
        drop(entry);
        // One that is larger than the limit can still wait alone.
        let size = u32::try_from(data.len()).map_or(MAX_WAITING, |size| size.min(MAX_WAITING));
        let Ok(_waiting) = self.waiting.try_acquire_many(size) else {
            debug!("Discarding an evicted response, because too many wait for the disk cache");
            return;
        };
        let mut state = self.opened().await;
        self.put(&mut state, &eviction, &data);
    }

    /// Like [`DiskCache::store`], but discard the responses if the cache is not open,
    /// rather than wait for it to be opened.
    pub(crate) async fn store_if_open(self: &Arc<Self>, eviction: Eviction, entry: CacheEntry) {
        if let Some(data) = serialize(&entry).await {
            self.put(&mut *self.state.lock().await, &eviction, &data);
        }
    }

    fn put(self: &Arc<Self>, state: &mut State, eviction: &Eviction, data: &[u8]) {
        self.with_store(state, |store| {
            if !eviction.is_current() {
                return Ok(());
            }
            store.put(eviction.key.as_ref(), data)
        });
    }

    /// Open the cache if it is closed, and wait for that, but no longer than `wait`.
    /// Returns whether it is open.
    pub(crate) async fn open_within(self: &Arc<Self>, wait: Duration) -> bool {
        timeout(wait, self.opened())
            .await
            .is_ok_and(|state| matches!(state.status, Status::Open(_)))
    }

    /// Remove everything from the disk cache. This never waits for the credential
    /// store: a cache that is not open is removed without its key. It must not be
    /// called from an asynchronous task, because it blocks.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) fn clear(&self) {
        let mut state = self.state.blocking_lock();
        self.records.lock().evicted.clear();
        if self.run(&mut state, CacheStore::clear).is_none() {
            self.remove_closed_store(&state);
        }
    }

    /// Sync and close the cache, for the rest of the session. Like
    /// [`DiskCache::clear`], it must not be called from an asynchronous task.
    pub(crate) fn close(&self) {
        self.shut(&mut self.state.blocking_lock());
        self.status_changed.notify_waiters();
    }

    /// Whether there is a response for `key` in the disk cache. It blocks.
    #[cfg(feature = "test-util")]
    pub fn contains(&self, key: &CacheKey) -> bool {
        match &self.state.blocking_lock().status {
            Status::Open(store) => store.contains(key.as_ref()),
            _ => false,
        }
    }
}

impl Drop for DiskCache {
    fn drop(&mut self) {
        let mut state = std::mem::replace(
            self.state.get_mut(),
            State {
                status: Status::Unavailable,
                lock: None,
                sync_scheduled: false,
            },
        );
        self.shut(&mut state);
    }
}

/// The complete responses of `entry`, as they are stored.
async fn serialize(entry: &CacheEntry) -> Option<Vec<u8>> {
    let entry = entry.read().await;
    let complete: Vec<&CachedResource> = entry
        .iter()
        .filter(|cached_resource| cached_resource.is_done())
        .collect();
    let data = postcard::to_stdvec(&*complete);
    if data.is_err() {
        error!("Could not serialize cached resource");
    }
    data.ok()
}

/// Run `action`, which must own the store it uses, and report a panic as damage.
/// redb doesn't check the pages it reads, and panics on one it can't interpret
/// (`Database::check_integrity` finds those, but reads the whole file). A store
/// that is dropped by the panic writes nothing more.
fn catch_damage<R>(action: impl FnOnce() -> Result<R, redb::Error>) -> Result<R, redb::Error> {
    catch_unwind(AssertUnwindSafe(action)).unwrap_or_else(|_| {
        Err(redb::Error::Corrupted(
            "redb panicked, probably on a damaged page".into(),
        ))
    })
}

/// Whether a cache that fails with `error` can never be read again, as opposed to
/// not now. One that another version of redb wrote, or that redb would have to
/// repair, counts.
fn is_permanent(error: &redb::Error) -> bool {
    match error {
        redb::Error::RepairAborted |
        redb::Error::UpgradeRequired(_) |
        redb::Error::Corrupted(_) |
        // A table is not what this version of the cache, or of redb, stores.
        redb::Error::TableTypeMismatch(_) |
        redb::Error::TypeDefinitionChanged(_) |
        redb::Error::TableIsMultimap(_) |
        redb::Error::TableIsNotMultimap(_) => true,
        // How redb reports a file that is not a database, or is cut short.
        redb::Error::Io(error) => matches!(
            error.kind(),
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
        ),
        _ => false,
    }
}

/// Take the lock of the cache in `directory`, which one process at a time holds.
/// redb locks its file too, but where the file system has no locks it goes on
/// without one.
fn lock(directory: &Path) -> io::Result<File> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(fs::TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "another process has the disk cache open",
        )),
        Err(fs::TryLockError::Error(error)) => Err(error),
    }
}

/// Remove the key of the disk cache in the engine's `cache_directory` from the
/// credential store, for when that directory is deleted. Call it first: the key is
/// found from a file in the directory.
pub fn delete_key(
    keyring: &Arc<CredentialStore>,
    cache_directory: &Path,
) -> Result<(), JarCryptoError> {
    key::delete(keyring, &cache_directory.join(DIRECTORY))
}

#[cfg(test)]
mod tests;
