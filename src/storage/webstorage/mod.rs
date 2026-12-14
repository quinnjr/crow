/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::borrow::ToOwned;
use std::collections::BTreeMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use keyring_core::CredentialStore;
use log::{error, warn};
use rustc_hash::FxHashMap;
use satellite_macros::MallocSizeOf;

use crate::base::generic_channel::{self, GenericReceiver, GenericSender};
use crate::base::id::WebViewId;
use crate::malloc_size_of::MallocSizeOf as _;
use crate::net_traits::pub_domains::registered_domain_name;
use crate::profile_traits::mem::{
    ProcessReports, ProfilerChan as MemProfilerChan, Report, ReportKind, perform_memory_report,
};
use crate::profile_traits::path;
use crate::storage::kv::{self, EncryptedStore, OpenKeyring, PendingClear};
use crate::storage_traits::webstorage_thread::{
    OriginDescriptor, WebStorageThreadMsg, WebStorageType,
};
use crate::url::{ImmutableOrigin, ServoUrl};

const QUOTA_SIZE_LIMIT: usize = 5 * 1024 * 1024;

/// The namespace of the store whose keys are the origins that use local storage.
const ORIGINS_NAMESPACE: &str = "localstorage-origins";

/// The namespace of the store that holds the local storage of `origin`.
fn local_storage_namespace(origin: &ImmutableOrigin) -> String {
    format!("localstorage:{}", origin.ascii_serialization())
}

pub trait WebStorageThreadFactory {
    fn new(
        config_dir: Option<PathBuf>,
        open_keyring: OpenKeyring,
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
    ) -> Self;
}

impl WebStorageThreadFactory for GenericSender<WebStorageThreadMsg> {
    /// Create a storage thread
    fn new(
        config_dir: Option<PathBuf>,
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
                    || WebStorageManager::new(port, config_dir, open_keyring).start(),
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
            let url =
                ServoUrl::parse(&descriptor.name).expect("Should always be able to parse origins.");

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
/// ask the user to unlock their keyring. Without one, nothing is kept.
#[derive(MallocSizeOf)]
struct LocalStorage {
    origins: StorageOrigins,
    data: FxHashMap<ImmutableOrigin, OriginEntry>,
    #[ignore_malloc_size_of = "Its size is bounded, and it has no useful heap data"]
    store: Option<EncryptedStore>,
    /// Where the store is, if it should be but could not be opened.
    #[ignore_malloc_size_of = "A path"]
    unavailable_store: Option<PathBuf>,
}

impl LocalStorage {
    fn open(config_dir: Option<&Path>, open_keyring: OpenKeyring) -> Self {
        let mut local_storage = LocalStorage {
            origins: StorageOrigins::default(),
            data: FxHashMap::default(),
            store: None,
            unavailable_store: None,
        };
        let Some(config_dir) = config_dir else {
            return local_storage;
        };
        let keyring = open_keyring();
        match kv::open(keyring.as_ref(), config_dir) {
            Ok(store) => {
                local_storage.origins = StorageOrigins::from_names(
                    load_or_empty(&store, ORIGINS_NAMESPACE).into_keys(),
                );
                local_storage.store = Some(store);
                local_storage.carry_out_pending_clears(keyring.as_ref(), config_dir);
            },
            Err(error) => {
                warn!("Local storage will only last for this session: {error:?}");
                local_storage.unavailable_store = Some(config_dir.to_path_buf());
            },
        }
        local_storage
    }

    /// Clear the sites that were to be cleared while the store was unavailable.
    fn carry_out_pending_clears(
        &mut self,
        keyring: Option<&Arc<CredentialStore>>,
        config_dir: &Path,
    ) {
        let requests = kv::pending_clears(keyring, config_dir);
        if requests.is_empty() {
            return;
        }
        for request in &requests {
            self.clear_data_for_sites(&request.sites);
        }
        let Some(store) = &self.store else {
            return;
        };
        match store.flush() {
            Ok(()) => requests.into_iter().for_each(PendingClear::done),
            Err(error) => warn!("Could not clear storage for sites: {error}"),
        }
    }

    /// The entries of `origin`, loaded from the store on first use.
    fn entry(&mut self, origin: &ImmutableOrigin) -> &mut OriginEntry {
        self.data.entry(origin.clone()).or_insert_with(|| {
            self.store
                .as_ref()
                .map(|store| load_or_empty(store, &local_storage_namespace(origin)))
                .unwrap_or_default()
                .into()
        })
    }

    fn set(&mut self, origin: &ImmutableOrigin, key: String, value: String) -> Option<String> {
        if self.origins.ensure_origin_descriptor(origin) &&
            let Some(store) = &self.store
        {
            store.set(ORIGINS_NAMESPACE, &origin.ascii_serialization(), "");
        }
        // Load the origin first, so that this returns the value from before.
        self.entry(origin);
        if let Some(store) = &self.store {
            store.set(&local_storage_namespace(origin), &key, &value);
        }
        self.entry(origin).insert(key, value)
    }

    fn remove(&mut self, origin: &ImmutableOrigin, key: &str) -> Option<String> {
        let old_value = self.entry(origin).remove(key);
        if old_value.is_some() &&
            let Some(store) = &self.store
        {
            store.remove(&local_storage_namespace(origin), key);
        }
        old_value
    }

    /// Returns whether there was anything to clear.
    fn clear(&mut self, origin: &ImmutableOrigin) -> bool {
        let entry = self.entry(origin);
        let had_data = !entry.inner().is_empty();
        entry.clear();
        // Even if nothing could be read, there may be entries on disk.
        if let Some(store) = &self.store {
            store.clear(&local_storage_namespace(origin));
        }
        had_data
    }

    fn clear_data_for_sites(&mut self, sites: &[String]) {
        for origin in self.origins.take_origins_for_sites(sites) {
            self.data.remove(&origin);
            if let Some(store) = &self.store {
                store.clear(&local_storage_namespace(&origin));
                store.remove(ORIGINS_NAMESPACE, &origin.ascii_serialization());
            }
        }
        if let Some(config_dir) = &self.unavailable_store &&
            let Err(error) = kv::queue_clear(config_dir, sites)
        {
            error!("Could not record that the storage of {sites:?} is to be cleared: {error:?}");
        }
    }
}

fn load_or_empty(store: &EncryptedStore, namespace: &str) -> BTreeMap<String, String> {
    store.load(namespace).unwrap_or_else(|error| {
        warn!("Could not read local storage: {error}");
        BTreeMap::new()
    })
}

struct WebStorageManager {
    port: GenericReceiver<WebStorageThreadMsg>,
    session_storage_origins: StorageOrigins,
    session_data: FxHashMap<WebViewId, FxHashMap<ImmutableOrigin, OriginEntry>>,
    config_dir: Option<PathBuf>,
    open_keyring: OpenKeyring,
    /// `None` until local storage is first used.
    local_storage: Option<LocalStorage>,
}

impl WebStorageManager {
    fn new(
        port: GenericReceiver<WebStorageThreadMsg>,
        config_dir: Option<PathBuf>,
        open_keyring: OpenKeyring,
    ) -> WebStorageManager {
        WebStorageManager {
            port,
            session_storage_origins: StorageOrigins::default(),
            session_data: FxHashMap::default(),
            config_dir,
            open_keyring,
            local_storage: None,
        }
    }
}

impl WebStorageManager {
    fn start(&mut self) {
        loop {
            match self.port.recv().unwrap() {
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
        self.local_storage.get_or_insert_with(|| {
            LocalStorage::open(self.config_dir.as_deref(), self.open_keyring)
        })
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
            WebStorageType::Local => Some(self.local_storage().entry(&origin)),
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
    ) -> &mut OriginEntry {
        match storage_type {
            WebStorageType::Session => {
                self.session_storage_origins
                    .ensure_origin_descriptor(&origin);
                self.session_data
                    .entry(webview_id)
                    .or_default()
                    .entry(origin)
                    .or_default()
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
        let entry = self.ensure_data_mut(storage_type, webview_id, origin.clone());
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
