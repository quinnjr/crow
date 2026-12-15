/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::borrow::ToOwned;
use std::collections::BTreeMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use keyring_core::CredentialStore;
use log::{error, warn};
use rustc_hash::{FxHashMap, FxHashSet};
use satellite_macros::MallocSizeOf;

use crate::base::generic_channel::{self, GenericReceiver, GenericSender};
use crate::base::id::WebViewId;
use crate::malloc_size_of::MallocSizeOf as _;
use crate::net_traits::pub_domains::registered_domain_name;
use crate::profile_traits::mem::{
    ProcessReports, ProfilerChan as MemProfilerChan, Report, ReportKind, perform_memory_report,
};
use crate::profile_traits::path;
use crate::storage::kv::{self, EncryptedStore, OpenKeyring};
use crate::storage_traits::webstorage_thread::{
    OriginDescriptor, WebStorageThreadMsg, WebStorageType,
};
use crate::url::{ImmutableOrigin, ServoUrl};

const QUOTA_SIZE_LIMIT: usize = 5 * 1024 * 1024;

/// The namespace of the store whose keys are the origins that use local storage.
const ORIGINS_NAMESPACE: &str = "localstorage-origins";

/// The namespace of the store that records the requests to clear sites that
/// have been carried out, by the name of their file. A request is recorded in
/// the same commit that clears its sites, so that it is never carried out
/// twice, even if its file could not be removed.
const HANDLED_CLEARS_NAMESPACE: &str = "handled-clears";

/// The namespace of the store that holds the local storage of `origin`.
fn local_storage_namespace(origin: &ImmutableOrigin) -> String {
    format!("localstorage:{}", origin.ascii_serialization())
}

pub trait WebStorageThreadFactory {
    /// With `temporary_storage`, local storage only lasts for the session, but
    /// clearing sites still removes their data from `config_dir`.
    fn new(
        config_dir: Option<PathBuf>,
        temporary_storage: bool,
        open_keyring: OpenKeyring,
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
    ) -> Self;
}

impl WebStorageThreadFactory for GenericSender<WebStorageThreadMsg> {
    /// Create a storage thread
    fn new(
        config_dir: Option<PathBuf>,
        temporary_storage: bool,
        open_keyring: OpenKeyring,
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
    ) -> GenericSender<WebStorageThreadMsg> {
        let (chan, port) = generic_channel::channel().unwrap();
        let chan2 = chan.clone();
        thread::Builder::new()
            .name("WebStorageManager".to_owned())
            .spawn(move || {
                mem_profiler_chan.run_with_memory_reporting(
                    || {
                        WebStorageManager::new(port, config_dir, temporary_storage, open_keyring)
                            .start()
                    },
                    reporter_name,
                    chan2,
                    WebStorageThreadMsg::CollectMemoryReport,
                );
            })
            .expect("Thread spawning failed");
        chan
    }
}

#[derive(Default, MallocSizeOf)]
pub struct StorageOrigins {
    // TODO: Consider grouping by eTLD+1
    // TODO: Consider ImmutableOrigin instead of String for tracking origins
    origin_descriptors: FxHashMap<String, OriginDescriptor>,
}

impl StorageOrigins {
    fn from_names(names: impl IntoIterator<Item = String>) -> Self {
        StorageOrigins {
            origin_descriptors: names
                .into_iter()
                .map(|name| (name.clone(), OriginDescriptor::new(name)))
                .collect(),
        }
    }

    /// Ensures that an origin descriptor exists for the given origin.
    ///
    /// Returns `true` if a new origin descriptor was created, or `false` if
    /// one already existed.
    fn ensure_origin_descriptor(&mut self, origin: &ImmutableOrigin) -> bool {
        let origin = origin.ascii_serialization().into_owned();
        match self.origin_descriptors.entry(origin.clone()) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(OriginDescriptor::new(origin));
                true
            },
        }
    }

    fn origin_descriptors(&self) -> Vec<OriginDescriptor> {
        self.origin_descriptors.values().cloned().collect()
    }

    fn take_origins_for_sites(&mut self, sites: &[String]) -> Vec<ImmutableOrigin> {
        // TODO: This can use `extract_if` once MSVR is bumbed (>=1.88)

        let mut result = Vec::new();

        self.origin_descriptors.retain(|_, descriptor| {
            let Ok(url) = ServoUrl::parse(&descriptor.name) else {
                warn!(
                    "Ignoring an origin that is not a URL: {:?}",
                    descriptor.name
                );
                return true;
            };

            let Some(domain) = registered_domain_name(&url) else {
                warn!("Failed to get a registered domain name for: {url}");
                return true;
            };
            let domain = domain.to_string();

            if sites.contains(&domain) {
                result.push(url.origin());
                false
            } else {
                true
            }
        });

        result
    }
}

#[derive(Clone, Default, MallocSizeOf)]
pub struct OriginEntry {
    tree: BTreeMap<String, String>,
    size: usize,
}

impl From<BTreeMap<String, String>> for OriginEntry {
    fn from(tree: BTreeMap<String, String>) -> Self {
        let size = tree
            .iter()
            .map(|(key, value)| key.len() + value.len())
            .sum();
        OriginEntry { tree, size }
    }
}

impl OriginEntry {
    pub fn inner(&self) -> &BTreeMap<String, String> {
        &self.tree
    }

    pub fn insert(&mut self, key: String, value: String) -> Option<String> {
        let key_len = key.len();
        let value_len = value.len();
        let old_value = self.tree.insert(key, value);
        let size_change = match &old_value {
            Some(old) => value_len as isize - old.len() as isize,
            None => (key_len + value_len) as isize,
        };
        self.size = (self.size as isize + size_change) as usize;
        old_value
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        let old_value = self.tree.remove(key);
        if let Some(old) = &old_value {
            self.size -= key.len() + old.len();
        }
        old_value
    }

    pub fn clear(&mut self) {
        self.tree.clear();
        self.size = 0;
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

/// The local storage of every origin used in this session, and the store that
/// keeps it on disk.
///
/// The store is only opened when local storage is first used, because that may
/// ask the user to unlock their keyring. Until it opens, local storage is kept
/// in memory, and saved once it does.
///
/// Another process may ask for sites to be cleared while this one has the store
/// open ([`kv::queue_clear`]). This one carries the request out as soon as it
/// sees it, before the next storage message, and never again after that: what
/// it wrote to those sites in between is cleared too. A request made while no
/// process has the store open is carried out when it is next opened, before
/// the changes made meanwhile by the process that opens it are saved.
#[derive(MallocSizeOf)]
struct LocalStorage {
    origins: StorageOrigins,
    data: FxHashMap<ImmutableOrigin, OriginEntry>,
    #[ignore_malloc_size_of = "Its size is bounded, and it has no useful heap data"]
    store: Option<EncryptedStore>,
    /// Whether the list of origins in the store has been read.
    origins_read: bool,
    /// Where the store is, if local storage is kept.
    #[ignore_malloc_size_of = "A path"]
    config_dir: Option<PathBuf>,
    /// The profile whose stored data clearing sites removes. Unlike
    /// `config_dir`, it is set with temporary storage too.
    #[ignore_malloc_size_of = "A path"]
    clear_dir: Option<PathBuf>,
    #[ignore_malloc_size_of = "Shared with the rest of the process"]
    keyring: Option<Arc<CredentialStore>>,
    /// When the requests to clear sites were last seen to change, by the file
    /// system's clock.
    #[ignore_malloc_size_of = "Plain data"]
    pending_clears_seen: Option<SystemTime>,
    /// When that change was first seen, by this process's clock.
    #[ignore_malloc_size_of = "Plain data"]
    pending_clears_seen_at: Option<Instant>,
    /// When to read again requests that could not be read, if there are any.
    #[ignore_malloc_size_of = "Plain data"]
    pending_clears_retry_at: Option<Instant>,
    /// The requests carried out, whose files are to be removed once the store
    /// has the clears on disk.
    #[ignore_malloc_size_of = "Names"]
    handled_clears: FxHashSet<String>,
    /// The changes made while the store could not be opened, to save in it
    /// if it can be later: for each origin, whether it was cleared, and the
    /// keys set (to `Some`) or removed (`None`) since.
    #[ignore_malloc_size_of = "Bounded by the data"]
    unsaved: FxHashMap<ImmutableOrigin, (bool, FxHashMap<String, Option<String>>)>,
    #[ignore_malloc_size_of = "A function"]
    open_keyring: OpenKeyring,
    /// The store being opened on another thread, so that a keyring that asks
    /// the user to unlock it does not hold up storage.
    #[ignore_malloc_size_of = "A channel"]
    opening: Option<Receiver<Opened>>,
    /// When to try to open the store again, if it could not be.
    #[ignore_malloc_size_of = "Plain data"]
    reopen_at: Option<Instant>,
}

/// How long to wait for the store to open, before going on with local storage
/// kept in memory until it does.
const FIRST_OPEN_WAIT: Duration = Duration::from_secs(5);

/// What opening the store on another thread came to.
type Opened = (
    Option<Arc<CredentialStore>>,
    Result<EncryptedStore, kv::KvError>,
);

/// How long to wait before trying again to open a store that could not be, in
/// milliseconds.
static REOPEN_DELAY_MILLIS: AtomicU64 = AtomicU64::new(30_000);

fn reopen_delay() -> Duration {
    Duration::from_millis(REOPEN_DELAY_MILLIS.load(Ordering::Relaxed))
}

/// Change how long to wait before trying again to open local storage, so that
/// tests need not wait for it.
#[doc(hidden)]
pub fn set_reopen_delay(delay: Duration) {
    let millis = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
    REOPEN_DELAY_MILLIS.store(millis, Ordering::Relaxed);
}

/// The site of an origin, as clearing sites names it.
fn site_of(origin: &ImmutableOrigin) -> Option<String> {
    let url = ServoUrl::parse(&origin.ascii_serialization()).ok()?;
    Some(registered_domain_name(&url)?.to_string())
}

/// How long a change to the requests to clear sites may leave the time the
/// directory was changed as it was. Some file systems keep it in steps of two
/// seconds; this allows a little more.
const PENDING_CLEARS_TICK: Duration = Duration::from_secs(3);

/// How soon to read again a request to clear sites that could not be read, or
/// to try again to remove one carried out.
const PENDING_CLEARS_RETRY: Duration = Duration::from_secs(1);

impl LocalStorage {
    /// `config_dir` is where to keep local storage, if anywhere, and
    /// `clear_dir` the profile whose stored data clearing sites removes.
    fn open(
        config_dir: Option<&Path>,
        clear_dir: Option<&Path>,
        open_keyring: OpenKeyring,
    ) -> Self {
        let mut local_storage = LocalStorage {
            origins: StorageOrigins::default(),
            data: FxHashMap::default(),
            store: None,
            origins_read: false,
            config_dir: config_dir.map(Path::to_path_buf),
            clear_dir: clear_dir.map(Path::to_path_buf),
            keyring: None,
            pending_clears_seen: None,
            pending_clears_seen_at: None,
            pending_clears_retry_at: None,
            handled_clears: FxHashSet::default(),
            unsaved: FxHashMap::default(),
            open_keyring,
            opening: None,
            reopen_at: None,
        };
        if config_dir.is_none() {
            return local_storage;
        }
        // Opening may wait for the user to unlock their keyring, so it is done
        // on another thread, and waited for only a little: meanwhile local
        // storage is kept in memory, and saved once the store opens.
        local_storage.start_opening();
        let finished = match &local_storage.opening {
            Some(opening) => match opening.recv_timeout(FIRST_OPEN_WAIT) {
                Err(RecvTimeoutError::Timeout) => None,
                Ok(opened) => Some(Ok(opened)),
                Err(RecvTimeoutError::Disconnected) => Some(Err(())),
            },
            None => None,
        };
        match finished {
            Some(opened) => local_storage.finish_opening(opened),
            None if local_storage.opening.is_some() => {
                warn!("Local storage is kept in memory until the keyring can be read, then saved")
            },
            None => {},
        }
        local_storage
    }

    /// If the store is not open, see whether it has opened on another thread,
    /// and if it could not be opened, try again now and then.
    fn try_to_reopen(&mut self) {
        if self.store.is_some() || self.config_dir.is_none() {
            return;
        }
        if let Some(opening) = &self.opening {
            let opened = match opening.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(opened) => Ok(opened),
                Err(TryRecvError::Disconnected) => Err(()),
            };
            self.finish_opening(opened);
            return;
        }
        if self.reopen_at.is_some_and(|at| Instant::now() >= at) {
            self.start_opening();
        }
    }

    /// Open the store on another thread.
    fn start_opening(&mut self) {
        let Some(config_dir) = self.config_dir.clone() else {
            return;
        };
        self.reopen_at = None;
        let (sender, receiver) = mpsc::channel();
        let open_keyring = self.open_keyring;
        let spawned = thread::Builder::new()
            .name("LocalStorageOpener".to_owned())
            .spawn(move || {
                let keyring = open_keyring();
                let result = kv::open(keyring.as_ref(), &config_dir);
                let _ = sender.send((keyring, result));
            });
        match spawned {
            Ok(_) => self.opening = Some(receiver),
            Err(error) => {
                warn!("Could not open local storage: {error}");
                self.reopen_at = Some(Instant::now() + reopen_delay());
            },
        }
    }

    /// Use the store if it opened, or try again later. `Err` if the thread
    /// that opened it stopped without an answer.
    fn finish_opening(&mut self, opened: Result<Opened, ()>) {
        self.opening = None;
        match opened {
            Ok((keyring, Ok(store))) => {
                self.keyring = keyring;
                self.adopt(store);
            },
            Ok((_, Err(error))) => {
                warn!("Local storage can't be kept for now, so it is tried again later: {error:?}");
                self.reopen_at = Some(Instant::now() + reopen_delay());
            },
            Err(()) => self.reopen_at = Some(Instant::now() + reopen_delay()),
        }
    }

    /// Use `store`, which has just opened. The requests to clear sites made
    /// while no process had it open are carried out first, and then what
    /// changed in this session meanwhile is saved in it.
    fn adopt(&mut self, store: EncryptedStore) {
        let used: Vec<String> = self.origins.origin_descriptors.keys().cloned().collect();
        // Made after the requests, so not cleared by them.
        let unsaved = std::mem::take(&mut self.unsaved);
        self.store = Some(store);
        self.read_origins();
        let Some(store) = &self.store else {
            return;
        };
        for (origin, (cleared, entries)) in unsaved {
            let namespace = local_storage_namespace(&origin);
            if cleared {
                store.clear(&namespace);
            }
            for (key, value) in entries {
                match value {
                    Some(value) => store.set(&namespace, &key, &value),
                    None => store.remove(&namespace, &key),
                }
            }
        }
        // Every origin used meanwhile, so that clearing its site finds it.
        for name in used {
            store.set(ORIGINS_NAMESPACE, &name, "");
        }
        // Read everything again, as it is on disk with the changes.
        self.data.clear();
    }

    /// Record a change made while the store is not open, to save later.
    fn unsaved_change(&mut self, origin: &ImmutableOrigin, key: Option<&str>, value: Option<&str>) {
        if self.store.is_some() || self.config_dir.is_none() {
            return;
        }
        let (cleared, entries) = self.unsaved.entry(origin.clone()).or_default();
        match key {
            Some(key) => {
                entries.insert(key.to_owned(), value.map(str::to_owned));
            },
            None => {
                *cleared = true;
                entries.clear();
            },
        }
    }

    /// Read the list of origins from the store, if it has not been read yet,
    /// and then carry out the requests to clear sites that were made while it
    /// could not be. Returns whether the list is read.
    fn read_origins(&mut self) -> bool {
        if self.origins_read {
            return true;
        }
        let Some(store) = &self.store else {
            return false;
        };
        let names = match store.load(ORIGINS_NAMESPACE) {
            Ok(names) => names,
            Err(error) => {
                warn!("Could not read which origins have local storage: {error}");
                return false;
            },
        };
        for name in names.into_keys() {
            self.origins
                .origin_descriptors
                .entry(name.clone())
                .or_insert_with(|| OriginDescriptor::new(name));
        }
        self.origins_read = true;
        self.carry_out_pending_clears();
        true
    }

    /// Carry out the requests to clear sites that another process, which could
    /// not open the store, made since this last looked. This runs before each
    /// message is handled.
    fn check_pending_clears(&mut self) {
        if !self.read_origins() {
            return;
        }
        let Some(config_dir) = &self.config_dir else {
            return;
        };
        let changed_at = kv::pending_clears_changed_at(config_dir);
        let now = Instant::now();
        let changed = changed_at != self.pending_clears_seen;
        if changed {
            self.pending_clears_seen = changed_at;
            self.pending_clears_seen_at = Some(now);
        }
        // A request added in the same step of the file system's clock as the
        // last change seen leaves the time as it was, so look again for a while
        // after a change is first seen. This is timed by this process's clock,
        // so a time in the future does not keep it looking.
        let recent = self
            .pending_clears_seen_at
            .is_some_and(|seen_at| now.duration_since(seen_at) < PENDING_CLEARS_TICK);
        let retry = self.pending_clears_retry_at.is_some_and(|at| now >= at);
        if changed || recent || retry {
            self.carry_out_pending_clears();
        }
    }

    /// Carry out the requests to clear sites that are waiting, and remove those
    /// whose clears are on disk.
    fn carry_out_pending_clears(&mut self) {
        let (Some(config_dir), Some(store)) = (self.config_dir.clone(), &self.store) else {
            return;
        };
        // Those carried out in an earlier session, whose files are left.
        match store.load(HANDLED_CLEARS_NAMESPACE) {
            Ok(handled) => self.handled_clears.extend(handled.into_keys()),
            Err(error) => {
                warn!("Could not read which requests to clear sites were carried out: {error}");
                self.pending_clears_retry_at = Some(Instant::now() + PENDING_CLEARS_RETRY);
                return;
            },
        }
        let found = kv::read_pending_clears(store, &config_dir, |path| {
            self.handled_clears.contains(&kv::pending_clear_name(path))
        });
        self.pending_clears_retry_at =
            (!found.kept.is_empty()).then(|| Instant::now() + PENDING_CLEARS_RETRY);
        for request in found.requests {
            self.clear_sites(&request.sites);
            let name = kv::pending_clear_name(request.path());
            // Recorded with the clear, so that it is never carried out again,
            // even in a later session if its file can't be removed.
            if let Some(store) = &self.store {
                store.set(HANDLED_CLEARS_NAMESPACE, &name, "");
            }
            self.handled_clears.insert(name);
        }
        self.remove_handled_clears(&config_dir);
    }

    /// Remove the files of the requests carried out, once their clears are on
    /// disk.
    fn remove_handled_clears(&mut self, config_dir: &Path) {
        if self.handled_clears.is_empty() {
            return;
        }
        let Some(store) = &self.store else {
            return;
        };
        if let Err(error) = store.flush() {
            warn!("Could not save the clearing of sites yet: {error}");
        } else {
            self.handled_clears.retain(|name| {
                if !kv::remove_pending_clear(config_dir, name) {
                    return true;
                }
                store.remove(HANDLED_CLEARS_NAMESPACE, name);
                false
            });
        }
        if !self.handled_clears.is_empty() {
            self.pending_clears_retry_at = Some(Instant::now() + PENDING_CLEARS_RETRY);
        }
    }

    /// The entries of `origin`, read from the store on first use, or `None` if
    /// they can't be read now. They are read again when next used.
    fn entry(&mut self, origin: &ImmutableOrigin) -> Option<&mut OriginEntry> {
        if !self.data.contains_key(origin) {
            let entries = match &self.store {
                Some(store) => match store.load(&local_storage_namespace(origin)) {
                    Ok(entries) => entries,
                    Err(error) => {
                        warn!("Could not read local storage: {error}");
                        return None;
                    },
                },
                None => BTreeMap::new(),
            };
            self.data.insert(origin.clone(), entries.into());
        }
        self.data.get_mut(origin)
    }

    /// Set a key of an origin whose entries have been read, and return its
    /// value from before.
    fn set(&mut self, origin: &ImmutableOrigin, key: String, value: String) -> Option<String> {
        if self.origins.ensure_origin_descriptor(origin) &&
            let Some(store) = &self.store
        {
            store.set(ORIGINS_NAMESPACE, &origin.ascii_serialization(), "");
        }
        if let Some(store) = &self.store {
            store.set(&local_storage_namespace(origin), &key, &value);
        }
        self.unsaved_change(origin, Some(&key), Some(&value));
        self.data
            .entry(origin.clone())
            .or_default()
            .insert(key, value)
    }

    fn remove(&mut self, origin: &ImmutableOrigin, key: &str) -> Option<String> {
        // Even if the origin can't be read now, the key may be on disk.
        let old_value = self.entry(origin).and_then(|entry| entry.remove(key));
        if let Some(store) = &self.store {
            store.remove(&local_storage_namespace(origin), key);
        }
        self.unsaved_change(origin, Some(key), None);
        old_value
    }

    /// Returns whether there was anything to clear.
    fn clear(&mut self, origin: &ImmutableOrigin) -> bool {
        let had_data = self.entry(origin).is_some_and(|entry| {
            let had_data = !entry.inner().is_empty();
            entry.clear();
            had_data
        });
        // Even if nothing could be read, the page asked for all of it to go.
        if let Some(store) = &self.store {
            store.clear(&local_storage_namespace(origin));
        }
        self.unsaved_change(origin, None, None);
        self.data.entry(origin.clone()).or_default();
        had_data
    }

    /// Clear the data of `sites`, as the user asked.
    fn clear_data_for_sites(&mut self, sites: &[String]) {
        let origins_read = self.read_origins();
        self.clear_sites(sites);
        let Some(clear_dir) = self.clear_dir.clone() else {
            return;
        };
        legacy::clear_data_for_sites(&clear_dir, sites);
        // The clear is reported done, so it must be on disk, or be done later.
        let flush_failed = match &self.store {
            Some(store) if origins_read => match store.flush() {
                Ok(()) => return,
                Err(error) => {
                    warn!("Could not save the clearing of sites yet: {error}");
                    true
                },
            },
            _ => false,
        };
        let path = match kv::queue_clear(&clear_dir, sites) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => {
                error!(
                    "Could not record that the storage of {sites:?} is to be cleared: {error:?}"
                );
                return;
            },
        };
        // With the store open, and the origins read, the clear has been made:
        // the request is only for if this stops before it is on disk, and goes
        // once it is. Otherwise, it is carried out when the origins can be
        // read, by this process or by the next to open the store.
        if flush_failed && let Some(store) = &self.store {
            let name = kv::pending_clear_name(&path);
            store.set(HANDLED_CLEARS_NAMESPACE, &name, "");
            self.handled_clears.insert(name);
            self.pending_clears_retry_at = Some(Instant::now() + PENDING_CLEARS_RETRY);
        }
    }

    /// Clear the data of `sites` in memory and in the store.
    fn clear_sites(&mut self, sites: &[String]) {
        for origin in self.origins.take_origins_for_sites(sites) {
            if let Some(store) = &self.store {
                store.clear(&local_storage_namespace(&origin));
                store.remove(ORIGINS_NAMESPACE, &origin.ascii_serialization());
            }
        }
        // Also origins that were only read, and changes not yet saved.
        let of_sites =
            |origin: &ImmutableOrigin| site_of(origin).is_some_and(|site| sites.contains(&site));
        self.data.retain(|origin, _| !of_sites(origin));
        self.unsaved.retain(|origin, _| !of_sites(origin));
    }
}

/// The plaintext files that local storage was kept in before the encrypted
/// store: `localstorage.json`, which lists the origins, and a SQLite database
/// per origin in `webstorage/`. Nothing reads them any more, but clearing a
/// site's data also removes it from them.
mod legacy {
    use std::fs;
    use std::path::Path;

    use log::warn;
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    use super::StorageOrigins;
    use crate::net::cookie_jar_crypto::write_private;

    const ORIGINS_FILE: &str = "localstorage.json";

    /// Where the database of an origin was.
    const NAMESPACE: Uuid = Uuid::from_bytes([
        0x37, 0x9e, 0x56, 0xb0, 0x1a, 0x76, 0x44, 0xc5, 0xa4, 0xdb, 0xe2, 0x18, 0xc5, 0xc8, 0xa3,
        0x5d,
    ]);

    #[derive(Deserialize, Serialize)]
    struct OriginsFile {
        origin_descriptors: serde_json::Map<String, serde_json::Value>,
    }

    pub(super) fn clear_data_for_sites(config_dir: &Path, sites: &[String]) {
        let path = config_dir.join(ORIGINS_FILE);
        let Ok(contents) = fs::read(&path) else {
            return;
        };
        let mut file: OriginsFile = match serde_json::from_slice(&contents) {
            Ok(file) => file,
            Err(error) => {
                warn!("Could not read {}: {error}", path.display());
                return;
            },
        };
        let mut origins = StorageOrigins::from_names(file.origin_descriptors.keys().cloned());
        for origin in origins.take_origins_for_sites(sites) {
            let name = origin.ascii_serialization();
            let directory = config_dir
                .join("webstorage")
                .join(Uuid::new_v5(&NAMESPACE, name.as_bytes()).to_string());
            match fs::remove_dir_all(&directory) {
                Ok(()) => {},
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                Err(error) => {
                    warn!("Could not remove {}: {error}", directory.display());
                    continue;
                },
            }
            file.origin_descriptors.remove(&*name);
        }
        let result = if file.origin_descriptors.is_empty() {
            fs::remove_file(&path)
        } else {
            serde_json::to_vec(&file)
                .map_err(std::io::Error::other)
                .and_then(|contents| write_private(&path, &contents))
        };
        if let Err(error) = result {
            warn!("Could not update {}: {error}", path.display());
        }
    }
}

struct WebStorageManager {
    port: GenericReceiver<WebStorageThreadMsg>,
    session_storage_origins: StorageOrigins,
    session_data: FxHashMap<WebViewId, FxHashMap<ImmutableOrigin, OriginEntry>>,
    config_dir: Option<PathBuf>,
    /// Whether local storage is to last only for the session.
    temporary_storage: bool,
    open_keyring: OpenKeyring,
    /// `None` until local storage is first used.
    local_storage: Option<LocalStorage>,
}

impl WebStorageManager {
    fn new(
        port: GenericReceiver<WebStorageThreadMsg>,
        config_dir: Option<PathBuf>,
        temporary_storage: bool,
        open_keyring: OpenKeyring,
    ) -> WebStorageManager {
        WebStorageManager {
            port,
            session_storage_origins: StorageOrigins::default(),
            session_data: FxHashMap::default(),
            config_dir,
            temporary_storage,
            open_keyring,
            local_storage: None,
        }
    }
}

impl WebStorageManager {
    fn start(&mut self) {
        loop {
            let message = self.port.recv().unwrap();
            if let Some(local_storage) = &mut self.local_storage {
                local_storage.try_to_reopen();
                local_storage.check_pending_clears();
            }
            match message {
                WebStorageThreadMsg::Length(sender, storage_type, webview_id, url) => {
                    self.length(sender, storage_type, webview_id, url)
                },
                WebStorageThreadMsg::Key(sender, storage_type, webview_id, url, index) => {
                    self.key(sender, storage_type, webview_id, url, index)
                },
                WebStorageThreadMsg::Keys(sender, storage_type, webview_id, url) => {
                    self.keys(sender, storage_type, webview_id, url)
                },
                WebStorageThreadMsg::SetItem(
                    sender,
                    storage_type,
                    webview_id,
                    url,
                    name,
                    value,
                ) => {
                    self.set_item(sender, storage_type, webview_id, url, name, value);
                },
                WebStorageThreadMsg::GetItem(sender, storage_type, webview_id, url, name) => {
                    self.request_item(sender, storage_type, webview_id, url, name)
                },
                WebStorageThreadMsg::RemoveItem(sender, storage_type, webview_id, url, name) => {
                    self.remove_item(sender, storage_type, webview_id, url, name);
                },
                WebStorageThreadMsg::Clear(sender, storage_type, webview_id, url) => {
                    self.clear(sender, storage_type, webview_id, url);
                },
                WebStorageThreadMsg::Clone {
                    sender,
                    src: src_webview_id,
                    dest: dest_webview_id,
                } => {
                    self.clone(src_webview_id, dest_webview_id);
                    let _ = sender.send(());
                },
                WebStorageThreadMsg::ListOrigins(sender, storage_type) => {
                    let _ = sender.send(self.origin_descriptors(storage_type));
                },
                WebStorageThreadMsg::ClearDataForSites(sender, storage_type, sites) => {
                    self.clear_data_for_sites(storage_type, &sites);
                    let _ = sender.send(());
                },
                WebStorageThreadMsg::CollectMemoryReport(sender) => {
                    let reports = self.collect_memory_reports();
                    sender.send(ProcessReports::new(reports));
                },
                WebStorageThreadMsg::Exit(sender) => {
                    // Close the store first, which saves the last changes.
                    self.local_storage = None;
                    let _ = sender.send(());
                    break;
                },
            }
        }
    }

    fn collect_memory_reports(&self) -> Vec<Report> {
        let mut reports = vec![];
        perform_memory_report(|ops| {
            reports.push(Report {
                path: path!["storage", "local"],
                kind: ReportKind::ExplicitJemallocHeapSize,
                size: self.local_storage.size_of(ops),
            });

            reports.push(Report {
                path: path!["storage", "session"],
                kind: ReportKind::ExplicitJemallocHeapSize,
                size: self.session_data.size_of(ops) + self.session_storage_origins.size_of(ops),
            });
        });
        reports
    }

    fn local_storage(&mut self) -> &mut LocalStorage {
        let local_storage = self.local_storage.get_or_insert_with(|| {
            let config_dir = self.config_dir.as_deref();
            let store_dir = config_dir.filter(|_| !self.temporary_storage);
            LocalStorage::open(store_dir, config_dir, self.open_keyring)
        });
        // If reading the list of origins failed before, try again.
        local_storage.read_origins();
        local_storage
    }

    fn select_data(
        &mut self,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
    ) -> Option<&OriginEntry> {
        match storage_type {
            WebStorageType::Session => self
                .session_data
                .get(&webview_id)
                .and_then(|origin_map| origin_map.get(&origin)),
            WebStorageType::Local => self.local_storage().entry(&origin).map(|entry| &*entry),
        }
    }

    /// The session storage of `origin`, if it has any.
    fn session_data_mut(
        &mut self,
        webview_id: WebViewId,
        origin: &ImmutableOrigin,
    ) -> Option<&mut OriginEntry> {
        self.session_data.get_mut(&webview_id)?.get_mut(origin)
    }

    fn ensure_data_mut(
        &mut self,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
    ) -> Option<&mut OriginEntry> {
        match storage_type {
            WebStorageType::Session => {
                self.session_storage_origins
                    .ensure_origin_descriptor(&origin);
                Some(
                    self.session_data
                        .entry(webview_id)
                        .or_default()
                        .entry(origin)
                        .or_default(),
                )
            },
            WebStorageType::Local => self.local_storage().entry(&origin),
        }
    }

    fn length(
        &mut self,
        sender: GenericSender<usize>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
    ) {
        let data = self.select_data(storage_type, webview_id, origin);
        sender
            .send(data.map_or(0, |entry| entry.inner().len()))
            .unwrap();
    }

    fn key(
        &mut self,
        sender: GenericSender<Option<String>>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
        index: u32,
    ) {
        let data = self.select_data(storage_type, webview_id, origin);
        let key = data
            .and_then(|entry| entry.inner().keys().nth(index as usize))
            .cloned();
        sender.send(key).unwrap();
    }

    fn keys(
        &mut self,
        sender: GenericSender<Vec<String>>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
    ) {
        let data = self.select_data(storage_type, webview_id, origin);
        let keys = data.map_or(vec![], |entry| entry.inner().keys().cloned().collect());

        sender.send(keys).unwrap();
    }

    /// Sends Ok(changed, Some(old_value)) in case there was a previous
    /// value with the same key name but with different value name
    /// otherwise sends Err(()) to indicate that the operation would result in
    /// exceeding the quota limit
    fn set_item(
        &mut self,
        sender: GenericSender<Result<(bool, Option<String>), ()>>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
        name: String,
        value: String,
    ) {
        // Local storage that can't be read now can't be checked against the
        // quota, so the change is refused as if it went over.
        let Some(entry) = self.ensure_data_mut(storage_type, webview_id, origin.clone()) else {
            sender.send(Err(())).unwrap();
            return;
        };
        let total_size = entry.size();

        let mut new_total_size = total_size + value.len();
        if let Some(old_value) = entry.inner().get(&name) {
            if old_value == &value {
                sender.send(Ok((false, None))).unwrap();
                return;
            }
            new_total_size -= old_value.len();
        } else {
            new_total_size += name.len();
        }

        let message = if new_total_size > QUOTA_SIZE_LIMIT {
            Err(())
        } else if storage_type == WebStorageType::Local {
            Ok((true, self.local_storage().set(&origin, name, value)))
        } else {
            Ok((true, entry.insert(name, value)))
        };
        sender.send(message).unwrap();
    }

    fn request_item(
        &mut self,
        sender: GenericSender<Option<String>>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
        name: String,
    ) {
        let data = self.select_data(storage_type, webview_id, origin);
        sender
            .send(data.and_then(|entry| entry.inner().get(&name)).cloned())
            .unwrap();
    }

    /// Sends Some(old_value) in case there was a previous value with the key name, otherwise sends None
    fn remove_item(
        &mut self,
        sender: GenericSender<Option<String>>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
        name: String,
    ) {
        let old_value = match storage_type {
            WebStorageType::Session => self
                .session_data_mut(webview_id, &origin)
                .and_then(|entry| entry.remove(&name)),
            WebStorageType::Local => self.local_storage().remove(&origin, &name),
        };
        sender.send(old_value).unwrap();
    }

    fn clear(
        &mut self,
        sender: GenericSender<bool>,
        storage_type: WebStorageType,
        webview_id: WebViewId,
        origin: ImmutableOrigin,
    ) {
        let changed = match storage_type {
            WebStorageType::Session => {
                self.session_data_mut(webview_id, &origin)
                    .is_some_and(|entry| {
                        let had_data = !entry.inner().is_empty();
                        entry.clear();
                        had_data
                    })
            },
            WebStorageType::Local => self.local_storage().clear(&origin),
        };
        sender.send(changed).unwrap();
    }

    fn clone(&mut self, src_webview_id: WebViewId, dest_webview_id: WebViewId) {
        let Some(src_origin_entries) = self.session_data.get(&src_webview_id) else {
            return;
        };

        let dest_origin_entries = src_origin_entries.clone();
        self.session_data
            .insert(dest_webview_id, dest_origin_entries);
    }

    fn origin_descriptors(&mut self, storage_type: WebStorageType) -> Vec<OriginDescriptor> {
        match storage_type {
            WebStorageType::Session => self.session_storage_origins.origin_descriptors(),
            WebStorageType::Local => self.local_storage().origins.origin_descriptors(),
        }
    }

    fn clear_data_for_sites(&mut self, storage_type: WebStorageType, sites: &[String]) {
        match storage_type {
            WebStorageType::Session => {
                let origins = self.session_storage_origins.take_origins_for_sites(sites);

                self.session_data.retain(|_, origins_map| {
                    for origin in &origins {
                        origins_map.remove(origin);
                    }
                    !origins_map.is_empty()
                });
            },
            WebStorageType::Local => self.local_storage().clear_data_for_sites(sites),
        }
    }
}
