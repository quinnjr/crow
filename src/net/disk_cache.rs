/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The HTTP disk cache: responses that the memory cache evicts are kept here,
//! encrypted, and move back to the memory cache when they are next used.
//!
//! The `network_http_disk_cache` preference names the cache's directory. It
//! holds the cache in `cache.redb` (see [`store`]), its data key in `key.id`
//! and `key.pq` (see [`key`]), under a key of its own in the operating system's
//! credential store, and a `lock` that one process at a time holds. Without a
//! credential store there is no disk cache. With temporary storage, the cache is
//! in a temporary directory, under a key that is never saved.
//!
//! The cache is opened when it is first used, not at startup, because the
//! credential store may have to wait for the user.

mod key;
mod store;

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use keyring_core::CredentialStore;
use log::{error, warn};
use satellite_macros::MallocSizeOf;
use tempfile::TempDir;
use tokio::sync::{Mutex as TokioMutex, RwLock as TokioRwLock};

use self::key::DATA_KEY_LEN;
use self::store::CacheStore;
use crate::config::pref;
use crate::net::cookie_jar_crypto::{JarCryptoError, system_store};
use crate::net::http_cache::{
    CacheEntry, CacheKey, CachedResource, HttpCacheAssignment, MemoryCacheLifecycle,
};

const STORE_FILE: &str = "cache.redb";
const LOCK_FILE: &str = "lock";

#[derive(Debug)]
pub(crate) enum CacheError {
    /// The data key could not be read or stored.
    Key(JarCryptoError),
    Database(redb::Error),
}

impl From<JarCryptoError> for CacheError {
    fn from(error: JarCryptoError) -> Self {
        CacheError::Key(error)
    }
}

impl From<io::Error> for CacheError {
    fn from(error: io::Error) -> Self {
        CacheError::Key(error.into())
    }
}

impl From<redb::DatabaseError> for CacheError {
    fn from(error: redb::DatabaseError) -> Self {
        CacheError::Database(error.into())
    }
}

impl From<redb::Error> for CacheError {
    fn from(error: redb::Error) -> Self {
        CacheError::Database(error)
    }
}

impl CacheError {
    /// Whether the cache can never be read again, as opposed to not now (the
    /// keyring is locked, or another process has the cache open). A cache that
    /// was not closed cleanly, or that another version of redb wrote, counts:
    /// it is started over rather than repaired, because what it held can be
    /// fetched again.
    fn is_permanent(&self) -> bool {
        match self {
            CacheError::Key(error) => !error.is_transient(),
            CacheError::Database(
                redb::Error::RepairAborted |
                redb::Error::UpgradeRequired(_) |
                redb::Error::Corrupted(_),
            ) => true,
            // How redb reports a file that is not a database, or is cut short.
            CacheError::Database(redb::Error::Io(error)) => matches!(
                error.kind(),
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
            ),
            CacheError::Database(_) => false,
        }
    }
}

/// Opens the credential store, if there is one.
type OpenKeyring = Arc<dyn Fn() -> Option<Arc<CredentialStore>> + Send + Sync>;

/// The files of an open cache.
struct OpenCache {
    store: CacheStore,
    /// Held while the cache is open. It is dropped after the store.
    _lock: File,
    /// The directory of a cache in temporary storage, removed with the cache.
    _temporary_directory: Option<TempDir>,
}

enum State {
    /// Not opened yet. It is opened when it is first used.
    Closed(PathBuf),
    /// Boxed, because the store is large and the other states are small.
    Open(Box<OpenCache>),
    /// It could not be opened this session.
    Unavailable,
}

/// Where the disk cache is.
enum Location {
    /// The directory that the `network_http_disk_cache` preference names.
    Directory(PathBuf),
    /// A temporary directory, for temporary storage.
    Temporary,
}

/// Where the disk cache is, given the `network_http_disk_cache` preference and
/// the `temporary_storage` option, or `None` if there is none.
fn location() -> Option<Location> {
    let directory = pref!(network_http_disk_cache);
    match (
        crate::config::opts::get().temporary_storage,
        directory.is_empty(),
    ) {
        (false, false) => Some(Location::Directory(directory.into())),
        (true, true) => Some(Location::Temporary),
        (true, false) => {
            error!(
                "Temporary storage cannot be set with explicit disk storage path. Disabling http_disk_cache"
            );
            None
        },
        (false, true) => None,
    }
}

/// The disk cache. There is one for [`HttpCacheAssignment::Public`] only:
/// private browsing writes nothing to the disk.
#[derive(MallocSizeOf)]
pub(crate) struct DiskCache {
    #[ignore_malloc_size_of = "Holds an index of hashes, and redb's own cache"]
    state: TokioMutex<State>,
    max_size: u64,
    #[ignore_malloc_size_of = "A function"]
    keyring: OpenKeyring,
}

impl DiskCache {
    /// The disk cache for `cache_assignment`, if there is one.
    pub(crate) fn new(
        cache_assignment: HttpCacheAssignment,
    ) -> (Option<Arc<DiskCache>>, MemoryCacheLifecycle) {
        if cache_assignment != HttpCacheAssignment::Public {
            return (None, MemoryCacheLifecycle::empty());
        }
        let max_size = pref!(network_http_disk_cache_size);
        let cache = match location() {
            Some(Location::Directory(directory)) => {
                Self::in_directory(directory, max_size, Arc::new(system_store))
            },
            Some(Location::Temporary) => match Self::temporary(max_size) {
                Ok(cache) => cache,
                Err(error) => {
                    warn!("There is no disk cache this session: {error:?}");
                    return (None, MemoryCacheLifecycle::empty());
                },
            },
            None => return (None, MemoryCacheLifecycle::empty()),
        };
        let cache = Arc::new(cache);
        (
            Some(cache.clone()),
            MemoryCacheLifecycle {
                disk_cache: Some(cache),
            },
        )
    }

    /// The cache in `directory`, which is opened when it is first used.
    fn in_directory(directory: PathBuf, max_size: u64, keyring: OpenKeyring) -> Self {
        Self {
            state: TokioMutex::new(State::Closed(directory)),
            max_size,
            keyring,
        }
    }

    /// A cache in a new temporary directory, under a key that is never saved.
    fn temporary(max_size: u64) -> Result<Self, CacheError> {
        let directory = tempfile::tempdir()?;
        let lock = lock(directory.path())?;
        let database = CacheStore::open_database(&directory.path().join(STORE_FILE))?;
        let key = zeroize::Zeroizing::new(rand::random::<[u8; DATA_KEY_LEN]>());
        let cache = OpenCache {
            store: CacheStore::new(database, &key, max_size)?,
            _lock: lock,
            _temporary_directory: Some(directory),
        };
        Ok(Self {
            state: TokioMutex::new(State::Open(Box::new(cache))),
            max_size,
            keyring: Arc::new(|| None),
        })
    }

    /// Open the cache in `directory`, creating it if there is none. A cache that
    /// can never be read again is removed, and a new one started. If it may be
    /// readable later, as when another process has it open, this fails and
    /// leaves it alone.
    fn open(
        keyring: Option<&Arc<CredentialStore>>,
        directory: &Path,
        max_size: u64,
    ) -> Result<OpenCache, CacheError> {
        let keyring = keyring.ok_or(JarCryptoError::NoKeyring)?;
        key::create_private_dir(directory)?;
        let lock = lock(directory)?;
        match Self::open_locked(keyring, directory, max_size) {
            Err(error) if error.is_permanent() => {
                warn!("Starting the disk cache over, because it can't be read: {error:?}");
                key::discard(keyring, directory);
                remove_store(directory);
                Self::open_locked(keyring, directory, max_size)
            },
            result => result,
        }
        .map(|store| OpenCache {
            store,
            _lock: lock,
            _temporary_directory: None,
        })
    }

    fn open_locked(
        keyring: &Arc<CredentialStore>,
        directory: &Path,
        max_size: u64,
    ) -> Result<CacheStore, CacheError> {
        let database = CacheStore::open_database(&directory.join(STORE_FILE))?;
        let key =
            key::load_or_create(keyring, directory, || Ok(CacheStore::is_unused(&database)?))?;
        Ok(CacheStore::new(database, &key, max_size)?)
    }

    /// Run `action` on the cache, opening it first if this is its first use.
    /// Returns `None` if the cache can't be opened.
    async fn with_store<R>(&self, action: impl FnOnce(&mut CacheStore) -> R) -> Option<R> {
        let mut state = self.state.lock().await;
        if let State::Closed(directory) = &*state {
            let (directory, keyring, max_size) =
                (directory.clone(), self.keyring.clone(), self.max_size);
            let opened = tokio::task::spawn_blocking(move || {
                Self::open(keyring().as_ref(), &directory, max_size)
            })
            .await;
            *state = match opened {
                Ok(Ok(cache)) => State::Open(Box::new(cache)),
                Ok(Err(error)) => {
                    warn!("There is no disk cache this session: {error:?}");
                    State::Unavailable
                },
                Err(error) => {
                    error!("Opening the disk cache failed: {error}");
                    State::Unavailable
                },
            };
        }
        match &mut *state {
            State::Open(cache) => Some(action(&mut cache.store)),
            State::Closed(_) | State::Unavailable => None,
        }
    }

    /// Take the response for `key` out of the disk cache, if it is there.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn get(&self, key: CacheKey) -> Option<Arc<TokioRwLock<Vec<CachedResource>>>> {
        let bytes = self
            .with_store(|store| {
                let _span = crate::profile_traits::trace_span!("query disk cache").entered();
                store.take(key.as_ref())
            })
            .await?;
        let bytes = match bytes {
            Ok(bytes) => bytes?,
            Err(error) => {
                error!("Could not read the disk cache: {error}");
                return None;
            },
        };
        let _span = crate::profile_traits::trace_span!("deserialize cache request").entered();
        let Ok(value) = postcard::from_bytes(&bytes) else {
            error!("Could not deserialize cached resource");
            return None;
        };
        Some(Arc::new(TokioRwLock::new(value)))
    }

    /// Store the complete responses of `entry` in the disk cache.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) async fn store(&self, key: CacheKey, entry: CacheEntry) {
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
        if let Some(Err(error)) = self
            .with_store(|store| store.put(key.as_ref(), &data))
            .await
        {
            error!("Could not store a response in the disk cache: {error}");
        }
    }

    /// Remove everything from the disk cache. It must not be called from an
    /// asynchronous task, because it blocks.
    #[satellite_macros::instrument(skip(self))]
    pub(crate) fn clear(&self) {
        let mut state = self.state.blocking_lock();
        if let State::Closed(directory) = &*state {
            *state = match Self::open((self.keyring)().as_ref(), directory, self.max_size) {
                Ok(cache) => State::Open(Box::new(cache)),
                Err(error) => {
                    // Clearing must not wait for the key: without it, the
                    // entries can only be removed with the whole file.
                    warn!("Removing the disk cache, which can't be opened: {error:?}");
                    if let Ok(_lock) = lock(directory) {
                        remove_store(directory);
                    }
                    State::Unavailable
                },
            };
        }
        if let State::Open(cache) = &mut *state &&
            let Err(error) = cache.store.clear()
        {
            error!("Could not clear the disk cache: {error}");
        }
    }
}

/// Take the lock of the cache in `directory`, which one process at a time holds.
/// redb locks its file too, but where the file system has no locks it goes on
/// without one.
fn lock(directory: &Path) -> Result<File, CacheError> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(fs::TryLockError::WouldBlock) => Err(redb::Error::DatabaseAlreadyOpen.into()),
        Err(fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

fn remove_store(directory: &Path) {
    let store = directory.join(STORE_FILE);
    if let Err(error) = fs::remove_file(&store) &&
        error.kind() != io::ErrorKind::NotFound
    {
        warn!("Could not remove {}: {error}", store.display());
    }
}

/// Remove the key of the disk cache in `directory` from the credential store,
/// for when the directory is deleted.
pub fn delete_key(keyring: &Arc<CredentialStore>, directory: &Path) -> Result<(), JarCryptoError> {
    key::delete(keyring, directory)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use keyring_core::mock;

    use super::*;
    use crate::url::ServoUrl;

    fn mock_keyring() -> Arc<CredentialStore> {
        mock::Store::new().unwrap()
    }

    /// The cache in `directory`, under `keyring`.
    fn cache(directory: &Path, keyring: &Arc<CredentialStore>) -> DiskCache {
        let keyring = keyring.clone();
        DiskCache::in_directory(
            directory.to_owned(),
            1000,
            Arc::new(move || Some(keyring.clone())),
        )
    }

    fn key(url: &str) -> CacheKey {
        CacheKey::from_url(ServoUrl::parse(url).unwrap())
    }

    fn entry() -> CacheEntry {
        Arc::new(TokioRwLock::new(vec![]))
    }

    async fn store_one(cache: &DiskCache) {
        cache.store(key("https://example.com/"), entry()).await;
    }

    async fn has_one(cache: &DiskCache) -> bool {
        cache.get(key("https://example.com/")).await.is_some()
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
    async fn the_cache_is_opened_when_first_used() {
        static OPENED: AtomicUsize = AtomicUsize::new(0);
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::in_directory(
            dir.path().to_owned(),
            1000,
            Arc::new(|| {
                OPENED.fetch_add(1, Ordering::SeqCst);
                Some(mock_keyring())
            }),
        );
        assert_eq!(OPENED.load(Ordering::SeqCst), 0);
        store_one(&cache).await;
        assert!(has_one(&cache).await);
        assert_eq!(OPENED.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn there_is_no_cache_without_a_keyring() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::in_directory(dir.path().to_owned(), 1000, Arc::new(|| None));
        store_one(&cache).await;
        assert!(!has_one(&cache).await);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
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
    async fn a_corrupt_cache_starts_over() {
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        store_one(&cache(dir.path(), &keyring)).await;
        fs::write(dir.path().join(STORE_FILE), b"not a database").unwrap();
        let cache = cache(dir.path(), &keyring);
        assert!(!has_one(&cache).await);
        store_one(&cache).await;
        assert!(has_one(&cache).await);
    }

    #[tokio::test]
    async fn a_cache_open_elsewhere_is_left_alone() {
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        let first = cache(dir.path(), &keyring);
        store_one(&first).await;
        let second = cache(dir.path(), &keyring);
        assert!(!has_one(&second).await);
        assert!(has_one(&first).await);
    }

    #[test]
    fn clear_empties_the_cache() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        let cache = cache(dir.path(), &keyring);
        runtime.block_on(store_one(&cache));
        cache.clear();
        assert!(!runtime.block_on(has_one(&cache)));
    }

    #[test]
    fn clear_empties_a_cache_that_was_not_used_yet() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        runtime.block_on(store_one(&cache(dir.path(), &keyring)));
        cache(dir.path(), &keyring).clear();
        assert!(!runtime.block_on(has_one(&cache(dir.path(), &keyring))));
    }

    #[test]
    fn clear_removes_a_cache_whose_key_is_unavailable() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        runtime.block_on(store_one(&cache(dir.path(), &keyring)));
        DiskCache::in_directory(dir.path().to_owned(), 1000, Arc::new(|| None)).clear();
        assert!(!dir.path().join(STORE_FILE).exists());
    }

    #[tokio::test]
    async fn a_temporary_cache_works_and_is_removed_with_it() {
        let cache = DiskCache::temporary(1000).unwrap();
        let directory = match &*cache.state.lock().await {
            State::Open(open) => open
                ._temporary_directory
                .as_ref()
                .unwrap()
                .path()
                .to_owned(),
            _ => unreachable!("a temporary cache is open from the start"),
        };
        store_one(&cache).await;
        assert!(has_one(&cache).await);
        drop(cache);
        assert!(!directory.exists());
    }

    #[test]
    fn deleting_the_key_makes_the_cache_start_over() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        runtime.block_on(store_one(&cache(dir.path(), &keyring)));
        delete_key(&keyring, dir.path()).unwrap();
        assert!(!runtime.block_on(has_one(&cache(dir.path(), &keyring))));
    }
}
