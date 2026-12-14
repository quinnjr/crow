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
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use keyring_core::CredentialStore;
use log::{error, warn};
use satellite_macros::MallocSizeOf;
use tokio::sync::{Mutex as TokioMutex, RwLock as TokioRwLock};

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
    /// Being opened, which may be waiting for the user to unlock the credential
    /// store. The file is not open yet.
    Opening,
    /// Boxed, because the store is large and the other states are small.
    Open(Box<CacheStore>),
    /// It could not be opened, or the engine is shutting down. It stays closed for
    /// the rest of the session.
    Unavailable,
}

struct State {
    status: Status,
    /// Held while the cache is open or being opened. It must be released after the
    /// store is closed, so it comes after `status`, which is dropped first.
    lock: Option<File>,
    /// Whether a task is waiting to sync the store.
    sync_scheduled: bool,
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
    /// Held by whoever is opening the cache, so that others wait for it. `state`
    /// is not held meanwhile, so that clearing and closing the cache don't wait
    /// for the credential store.
    #[ignore_malloc_size_of = "Holds nothing"]
    opening: Arc<TokioMutex<()>>,
    /// How many times the cache was cleared. See [`DiskCache::generation`].
    #[ignore_malloc_size_of = "Holds nothing"]
    generation: AtomicU64,
    #[ignore_malloc_size_of = "Holds nothing"]
    sync_interval: Duration,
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
        )
    }

    fn with_key(
        cache_directory: &Path,
        max_size: u64,
        key: KeySource,
        sync_interval: Duration,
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
            opening: Default::default(),
            generation: AtomicU64::new(0),
            sync_interval,
        })
    }

    /// Identifies the cache's contents since it was last cleared. A response that
    /// is stored later must be stored with the generation it was evicted in, so
    /// that it doesn't come back after the cache is cleared.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Open the cache, creating it if there is none. This blocks, possibly until
    /// the user unlocks the credential store, and leaves the cache open or
    /// unavailable.
    fn open(&self) {
        let keyring = match &self.key {
            KeySource::Keyring(open) => match open() {
                Some(keyring) => Some(keyring),
                None => {
                    warn!("There is no disk cache this session, because there is no keyring");
                    self.state.blocking_lock().status = Status::Unavailable;
                    return;
                },
            },
            KeySource::Session(_) => None,
        };
        {
            let mut state = self.state.blocking_lock();
            if !matches!(state.status, Status::Closed) {
                return;
            }
            match key::create_private_dir(&self.directory).and_then(|_| lock(&self.directory)) {
                Ok(lock) => {
                    state.lock = Some(lock);
                    state.status = Status::Opening;
                },
                Err(error) => {
                    warn!("There is no disk cache this session: {error}");
                    state.status = Status::Unavailable;
                    return;
                },
            }
        }

        let key = self.data_key(keyring.as_ref());

        let mut state = self.state.blocking_lock();
        if matches!(state.status, Status::Opening) {
            state.status = match key {
                Ok(key) => match self.open_store(&key) {
                    Ok(store) => Status::Open(Box::new(store)),
                    Err(error) => {
                        warn!("There is no disk cache this session: {error}");
                        Status::Unavailable
                    },
                },
                Err(error) => {
                    warn!("There is no disk cache this session, without its key: {error:?}");
                    Status::Unavailable
                },
            };
        }
        if !matches!(state.status, Status::Open(_)) {
            state.lock = None;
        }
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
        self.remove_store();
        key::create(keyring, &self.directory)
    }

    /// Open the cache's file. One that can never be read again is removed, and a
    /// new one started: what it held can be fetched again.
    fn open_store(&self, key: &DataKey) -> Result<CacheStore, redb::Error> {
        let open = || {
            let database = CacheStore::open_database(&self.directory.join(STORE_FILE))?;
            CacheStore::new(database, key, self.max_size)
        };
        match open() {
            Err(error) if is_permanent(&error) => {
                warn!("Starting the disk cache over, because it can't be read: {error}");
                self.remove_store();
                open()
            },
            result => result,
        }
    }

    /// Remove the cache's file. It must not be open, and the lock must be held.
    fn remove_store(&self) {
        let store = self.directory.join(STORE_FILE);
        if let Err(error) = fs::remove_file(&store) &&
            error.kind() != io::ErrorKind::NotFound
        {
            error!("Could not remove {}: {error}", store.display());
        }
    }

    /// Run `action` on the cache, opening it first if it is closed. Returns `None`
    /// if the cache can't be opened, or if the action fails. Once redb has had an
    /// I/O error it refuses everything until it is reopened, so a failure closes
    /// the cache, and the next use opens it again.
    async fn with_store<R>(
        self: &Arc<Self>,
        action: impl FnOnce(&mut CacheStore) -> Result<R, redb::Error>,
    ) -> Option<R> {
        let mut state = self.state.lock().await;
        if matches!(state.status, Status::Closed | Status::Opening) {
            drop(state);
            // The guard goes with the blocking task, which goes on if this one is
            // cancelled.
            let opening = self.opening.clone().lock_owned().await;
            if matches!(self.state.lock().await.status, Status::Closed) {
                let cache = self.clone();
                let opened = tokio::task::spawn_blocking(move || {
                    let _opening = opening;
                    cache.open();
                });
                if let Err(error) = opened.await {
                    error!("Opening the disk cache failed: {error}");
                }
            }
            state = self.state.lock().await;
        }
        let state = &mut *state;
        let Status::Open(store) = &mut state.status else {
            return None;
        };
        match action(store) {
            Ok(result) => {
                if store.is_unsynced() && !state.sync_scheduled {
                    state.sync_scheduled = true;
                    self.schedule_sync();
                }
                Some(result)
            },
            Err(error) => {
                error!("Closing the disk cache, because it failed: {error}");
                state.status = Status::Closed;
                if is_permanent(&error) {
                    self.remove_store();
                }
                state.lock = None;
                None
            },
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
            if let Status::Open(store) = &mut state.status &&
                let Err(error) = store.sync()
            {
                error!("Closing the disk cache, because it could not be synced: {error}");
                state.status = Status::Closed;
                state.lock = None;
            }
        });
        if let Err(error) = synced.await {
            error!("Syncing the disk cache failed: {error}");
        }
    }

    /// Take the response for `key` out of the disk cache, if it is there.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn get(
        self: &Arc<Self>,
        key: CacheKey,
    ) -> Option<Arc<TokioRwLock<Vec<CachedResource>>>> {
        let bytes = self
            .with_store(|store| {
                let _span = crate::profile_traits::trace_span!("query disk cache").entered();
                store.take(key.as_ref())
            })
            .await??;
        let _span = crate::profile_traits::trace_span!("deserialize cache request").entered();
        let Ok(value) = postcard::from_bytes(&bytes) else {
            error!("Could not deserialize cached resource");
            return None;
        };
        Some(Arc::new(TokioRwLock::new(value)))
    }

    /// Store the complete responses of `entry` in the disk cache, unless it was
    /// cleared since `generation` (see [`DiskCache::generation`]).
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn store(self: &Arc<Self>, key: CacheKey, entry: CacheEntry, generation: u64) {
        let data = {
            let entry = entry.read().await;
            let complete: Vec<&CachedResource> = entry
                .iter()
                .filter(|cached_resource| cached_resource.is_done())
                .collect();
            match postcard::to_stdvec(&*complete) {
                Ok(data) => data,
                Err(_) => {
                    error!("Could not serialize cached resource");
                    return;
                },
            }
        };
        self.with_store(|store| {
            if self.generation() != generation {
                return Ok(());
            }
            store.put(key.as_ref(), &data)
        })
        .await;
    }

    /// Remove everything from the disk cache. This never waits for the credential
    /// store: a cache that is not open is removed without its key. It must not be
    /// called from an asynchronous task, because it blocks.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) fn clear(&self) {
        let mut state = self.state.blocking_lock();
        self.generation.fetch_add(1, Ordering::AcqRel);
        match &mut state.status {
            Status::Open(store) => {
                let Err(error) = store.clear() else {
                    return;
                };
                warn!("Removing the disk cache, because it could not be cleared: {error}");
                state.status = Status::Closed;
                self.remove_store();
                state.lock = None;
            },
            // The cache's lock is held, and its file is not open yet.
            Status::Opening => self.remove_store(),
            Status::Closed | Status::Unavailable => match lock(&self.directory) {
                Ok(_lock) => self.remove_store(),
                // There is no cache yet.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {},
                Err(error) => error!("Could not clear the disk cache: {error}"),
            },
        }
    }

    /// Sync and close the cache, for the rest of the session. Like
    /// [`DiskCache::clear`], it must not be called from an asynchronous task.
    pub(crate) fn close(&self) {
        let mut state = self.state.blocking_lock();
        // Dropping the store syncs it. Whoever is opening the cache still needs the
        // lock, and releases it.
        if !matches!(
            std::mem::replace(&mut state.status, Status::Unavailable),
            Status::Opening
        ) {
            state.lock = None;
        }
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

/// Whether a cache that fails with `error` can never be read again, as opposed to
/// not now. One that another version of redb wrote, or that redb would have to
/// repair, counts.
fn is_permanent(error: &redb::Error) -> bool {
    match error {
        redb::Error::RepairAborted |
        redb::Error::UpgradeRequired(_) |
        redb::Error::Corrupted(_) => true,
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
