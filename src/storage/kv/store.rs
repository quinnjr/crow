/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The encrypted store itself, given its data key. See the parent module.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _};
use hkdf::Hkdf;
use log::{error, warn};
use parking_lot::{Condvar, Mutex, RwLock};
use redb::{
    CompactionMode, Database, ReadTransaction, ReadableDatabase, ReadableTable, TableDefinition,
    TableError,
};
use rustc_hash::FxHashMap;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::net::cookie_jar_crypto::OpeningKeys;

/// How long a change may wait, so that a burst of changes is one commit. This
/// is also how much a crash can lose.
const COMMIT_DELAY: Duration = Duration::from_secs(1);
/// How long to wait after a failed commit, such as on a full disk.
const RETRY_DELAY: Duration = Duration::from_secs(30);
/// How often to try to commit what is left when the store is closed.
const CLOSE_ATTEMPTS: u32 = 3;
/// How long to wait between those tries.
const CLOSE_RETRY_DELAY: Duration = Duration::from_millis(200);
/// The pages redb may keep in memory. Callers keep what they read, so a large
/// cache (redb's default is 1 GiB) would only hold it twice.
const CACHE_SIZE: usize = 4 * 1024 * 1024;

/// The least unused space, in bytes, worth compacting the file for on closing.
const MIN_UNUSED_TO_COMPACT: u64 = 1024 * 1024;
/// How many times larger than its contents the file may grow before it is compacted.
const COMPACT_FACTOR: u64 = 4;

pub const DATA_KEY_LEN: usize = 32;
const TAG_LEN: usize = 16;
const DISK_KEY_LEN: usize = 2 * TAG_LEN;
const NONCE_LEN: usize = 12;
/// Entries smaller than this are not worth compressing.
const MIN_COMPRESS_LEN: usize = 128;
const RAW: u8 = 0;
const LZ4: u8 = 1;

const ENTRIES: TableDefinition<&[u8; DISK_KEY_LEN], &[u8]> = TableDefinition::new("entries");

/// The changes to one namespace that have not been committed.
#[derive(Clone, Default)]
struct Changes {
    /// Remove everything in the namespace before applying `entries`.
    clear: bool,
    /// The new value of each changed key, or `None` if it was removed.
    entries: FxHashMap<String, Option<String>>,
}

impl Changes {
    fn apply_to(&self, data: &mut BTreeMap<String, String>) {
        if self.clear {
            data.clear();
        }
        for (key, value) in &self.entries {
            match value {
                Some(value) => data.insert(key.clone(), value.clone()),
                None => data.remove(key),
            };
        }
    }

    /// Put `older` changes underneath these.
    fn rebase(&mut self, older: &Changes) {
        if self.clear {
            return;
        }
        self.clear = older.clear;
        for (key, value) in &older.entries {
            self.entries
                .entry(key.clone())
                .or_insert_with(|| value.clone());
        }
    }
}

type Batch = FxHashMap<String, Changes>;

#[derive(Default)]
struct State {
    pending: Batch,
    /// The batch the writer is committing. Readers apply it too, because they
    /// can't tell whether their snapshot of the database already has it.
    committing: Arc<Batch>,
    closing: bool,
    /// Whether anything was committed since the store was opened.
    changed: bool,
}

struct Shared {
    /// `None` while it is being opened again after a failure to write it.
    database: RwLock<Option<Database>>,
    /// The database file.
    path: PathBuf,
    /// The pseudorandom key that every other key is expanded from.
    keys: Hkdf<Sha256>,
    state: Mutex<State>,
    wake_writer: Condvar,
    /// Held while a batch is taken and committed.
    commit_lock: Mutex<()>,
}

/// An encrypted map from (namespace, key) to value, kept in one file.
///
/// Changes return at once. A writer thread commits them, and dropping the store
/// commits what is left.
pub struct EncryptedStore {
    path: PathBuf,
    shared: Arc<Shared>,
    writer: Option<JoinHandle<()>>,
    /// Keeps other processes out of the store until this is dropped, after the
    /// writer is done.
    _lock: super::StoreLock,
    /// The keys that open the requests to clear sites sealed to the store.
    request_keys: OpeningKeys,
}

impl EncryptedStore {
    /// Open the database file, which also locks it.
    pub fn open_database(path: &Path) -> Result<Database, redb::DatabaseError> {
        Database::builder().set_cache_size(CACHE_SIZE).create(path)
    }

    /// Whether nothing was ever committed to `database`.
    pub fn is_unused(database: &Database) -> Result<bool, redb::Error> {
        Ok(database.begin_read()?.list_tables()?.next().is_none())
    }

    /// The store in `database`, which is the file at `path`.
    pub fn new(
        database: Database,
        path: PathBuf,
        data_key: &[u8; DATA_KEY_LEN],
        lock: super::StoreLock,
        request_keys: OpeningKeys,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            database: RwLock::new(Some(database)),
            path: path.clone(),
            keys: Hkdf::new(Some(b"satellite kv store v1"), data_key),
            state: Mutex::default(),
            wake_writer: Condvar::new(),
            commit_lock: Mutex::new(()),
        });
        let writer = thread::Builder::new()
            .name("KvStoreWriter".to_owned())
            .spawn({
                let shared = shared.clone();
                move || shared.run_writer()
            })?;
        Ok(Self {
            path,
            shared,
            writer: Some(writer),
            _lock: lock,
            request_keys,
        })
    }

    /// The keys that open the requests to clear sites sealed to the store, held
    /// so that reading them needs no credential store.
    pub fn request_keys(&self) -> &OpeningKeys {
        &self.request_keys
    }

    /// Every entry of `namespace`, including changes that are not committed yet.
    pub fn load(&self, namespace: &str) -> Result<BTreeMap<String, String>, redb::Error> {
        let (transaction, committing, pending) = {
            let state = self.shared.state.lock();
            (
                self.shared.begin_read()?,
                state.committing.clone(),
                state.pending.get(namespace).cloned(),
            )
        };
        let mut data = self.shared.read_namespace(&transaction, namespace)?;
        if let Some(changes) = committing.get(namespace) {
            changes.apply_to(&mut data);
        }
        if let Some(changes) = pending {
            changes.apply_to(&mut data);
        }
        Ok(data)
    }

    /// Commit the changes made so far, and wait until they are on the disk.
    pub fn flush(&self) -> Result<(), redb::Error> {
        self.shared.commit_pending()
    }

    pub fn set(&self, namespace: &str, key: &str, value: &str) {
        self.change(namespace, |changes| {
            changes
                .entries
                .insert(key.to_owned(), Some(value.to_owned()));
        });
    }

    pub fn remove(&self, namespace: &str, key: &str) {
        self.change(namespace, |changes| {
            changes.entries.insert(key.to_owned(), None);
        });
    }

    /// Remove every entry of `namespace`.
    pub fn clear(&self, namespace: &str) {
        self.change(namespace, |changes| {
            changes.clear = true;
            changes.entries.clear();
        });
    }

    fn change(&self, namespace: &str, change: impl FnOnce(&mut Changes)) {
        let mut state = self.shared.state.lock();
        let was_idle = state.pending.is_empty();
        match state.pending.get_mut(namespace) {
            Some(changes) => change(changes),
            None => change(state.pending.entry(namespace.to_owned()).or_default()),
        }
        if was_idle {
            self.shared.wake_writer.notify_one();
        }
    }
}

impl Drop for EncryptedStore {
    fn drop(&mut self) {
        self.shared.state.lock().closing = true;
        self.shared.wake_writer.notify_one();
        if let Some(writer) = self.writer.take() &&
            writer.join().is_err()
        {
            error!("The storage writer panicked");
        }
        // The writer is gone, so this is the last reference.
        if let Some(shared) = Arc::get_mut(&mut self.shared) &&
            shared.state.get_mut().changed &&
            let Some(database) = shared.database.get_mut() &&
            let Err(error) = compact_if_sparse(database, &self.path)
        {
            warn!("Could not compact storage: {error}");
        }
    }
}

/// Shrink the file if most of it holds nothing, as after much was removed.
fn compact_if_sparse(database: &mut Database, path: &Path) -> Result<(), redb::Error> {
    let transaction = database.begin_write()?;
    let stats = transaction.stats()?;
    transaction.abort()?;
    let live = stats.stored_bytes() + stats.metadata_bytes();
    if should_compact(std::fs::metadata(path)?.len(), live) {
        database.compact(CompactionMode::Maximum)?;
    }
    Ok(())
}

/// Whether a file of `file_len` bytes that holds `live` bytes of entries and
/// tree is worth compacting.
///
/// Compaction can't help much below this: values a little over half a page
/// still take a page each, and the next commit after a compaction grows the
/// file again, to about twice its size. A lower bound would compact on every
/// close.
#[doc(hidden)]
pub fn should_compact(file_len: u64, live: u64) -> bool {
    file_len > COMPACT_FACTOR * live + MIN_UNUSED_TO_COMPACT
}

impl Shared {
    fn run_writer(&self) {
        let mut delay = COMMIT_DELAY;
        let mut close_attempts = 0;
        loop {
            {
                let mut state = self.state.lock();
                while state.pending.is_empty() && !state.closing {
                    self.wake_writer.wait(&mut state);
                }
                if !state.closing {
                    // Let more changes join the batch. Only closing cuts this short.
                    self.wake_writer
                        .wait_while_for(&mut state, |state| !state.closing, delay);
                }
            }
            let failed = match self.commit_pending() {
                Ok(()) => {
                    delay = COMMIT_DELAY;
                    false
                },
                Err(error) => {
                    error!("Could not save storage: {error}");
                    delay = RETRY_DELAY;
                    true
                },
            };
            let state = self.state.lock();
            if state.closing && state.pending.is_empty() {
                return;
            }
            if state.closing && failed {
                close_attempts += 1;
                if close_attempts >= CLOSE_ATTEMPTS {
                    let entries: usize = state
                        .pending
                        .values()
                        .map(|changes| changes.entries.len() + usize::from(changes.clear))
                        .sum();
                    error!(
                        "Lost {entries} changes to storage in {} namespaces, which could not be saved",
                        state.pending.len()
                    );
                    return;
                }
                drop(state);
                thread::sleep(CLOSE_RETRY_DELAY);
                continue;
            }
            // Don't wait for a change that is already pending.
            if !state.pending.is_empty() {
                self.wake_writer.notify_one();
            }
            drop(state);
        }
    }

    fn begin_read(&self) -> Result<redb::ReadTransaction, redb::Error> {
        self.with_database(|database| Ok(database.begin_read()?))
    }

    fn begin_write(&self) -> Result<redb::WriteTransaction, redb::Error> {
        self.with_database(|database| Ok(database.begin_write()?))
    }

    /// Call `f` with the database. If redb refuses it because a write failed
    /// before, open it again and retry once.
    fn with_database<T>(
        &self,
        f: impl Fn(&Database) -> Result<T, redb::Error>,
    ) -> Result<T, redb::Error> {
        match self.try_with_database(&f) {
            Err(redb::Error::PreviousIo) => {
                self.reopen();
                self.try_with_database(&f)
            },
            result => result,
        }
    }

    /// Call `f` with the database, opening it again first if that failed
    /// before, as when a transaction kept the file open.
    fn try_with_database<T>(
        &self,
        f: &impl Fn(&Database) -> Result<T, redb::Error>,
    ) -> Result<T, redb::Error> {
        if let Some(database) = self.database.read().as_ref() {
            return f(database);
        }
        let mut database = self.database.write();
        if database.is_none() {
            *database = Some(EncryptedStore::open_database(&self.path)?);
        }
        f(database.as_ref().ok_or(redb::Error::PreviousIo)?)
    }

    /// After a write fails, redb refuses everything until the database is
    /// opened again. If it can't be opened now, it is tried again when next
    /// used.
    fn reopen(&self) {
        let mut database = self.database.write();
        // Close it first, as it holds the file's lock.
        *database = None;
        match EncryptedStore::open_database(&self.path) {
            Ok(reopened) => *database = Some(reopened),
            Err(error) => warn!("Could not open storage again yet: {error}"),
        }
    }

    /// Commit the pending changes, if there are any. On failure they stay pending.
    fn commit_pending(&self) -> Result<(), redb::Error> {
        // Batches must reach the database in the order they were taken.
        let _commit = self.commit_lock.lock();
        let batch = {
            let mut state = self.state.lock();
            if state.pending.is_empty() {
                return Ok(());
            }
            let batch = Arc::new(std::mem::take(&mut state.pending));
            state.committing = batch.clone();
            batch
        };

        let result = self.commit(&batch);
        if result.is_err() {
            // redb refuses everything after a failed write until it is opened
            // again, so do that now, not when it is next used.
            self.reopen();
        }

        let mut state = self.state.lock();
        state.committing = Arc::default();
        match result {
            Ok(()) => state.changed = true,
            Err(_) => {
                for (namespace, changes) in batch.iter() {
                    state
                        .pending
                        .entry(namespace.clone())
                        .or_default()
                        .rebase(changes);
                }
            },
        }
        result
    }

    /// Write `batch` in one transaction, and wait until it is on the disk.
    fn commit(&self, batch: &Batch) -> Result<(), redb::Error> {
        let transaction = self.begin_write()?;
        {
            let mut table = transaction.open_table(ENTRIES)?;
            for (namespace, changes) in batch {
                let keys = NamespaceKeys::new(&self.keys, namespace);
                if changes.clear {
                    let (first, last) = keys.range();
                    table.retain_in(&first..=&last, |_, _| false)?;
                }
                for (key, value) in &changes.entries {
                    let disk_key = keys.disk_key(key);
                    match value {
                        Some(value) => {
                            table.insert(&disk_key, &keys.seal(&disk_key, key, value)[..])?;
                        },
                        None => {
                            table.remove(&disk_key)?;
                        },
                    }
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    fn read_namespace(
        &self,
        transaction: &ReadTransaction,
        namespace: &str,
    ) -> Result<BTreeMap<String, String>, redb::Error> {
        let table = match transaction.open_table(ENTRIES) {
            // Nothing has been committed yet.
            Err(TableError::TableDoesNotExist(_)) => return Ok(BTreeMap::new()),
            result => result?,
        };
        let keys = NamespaceKeys::new(&self.keys, namespace);
        let (first, last) = keys.range();
        let mut data = BTreeMap::new();
        for entry in table.range(&first..=&last)? {
            let (disk_key, sealed) = entry?;
            match keys.open(disk_key.value(), sealed.value()) {
                Some((key, value)) => {
                    data.insert(key, value);
                },
                None => warn!("Ignoring a storage entry that can't be decrypted"),
            }
        }
        Ok(data)
    }
}

/// The keys of one namespace. Each namespace has its own, so that one origin
/// can't use up the number of random nonces that are safe with another's key.
struct NamespaceKeys {
    cipher: Aes256Gcm,
    /// Identifies the namespace on disk without revealing it.
    tag: [u8; TAG_LEN],
    key_tags: Hkdf<Sha256>,
}

impl NamespaceKeys {
    fn new(keys: &Hkdf<Sha256>, namespace: &str) -> Self {
        let mut encryption_key = Zeroizing::new([0; 32]);
        expand(
            keys,
            &[b"entry encryption\0", namespace.as_bytes()],
            &mut encryption_key[..],
        );
        let mut tag_key = Zeroizing::new([0; 32]);
        expand(
            keys,
            &[b"key tags\0", namespace.as_bytes()],
            &mut tag_key[..],
        );
        let mut tag = [0; TAG_LEN];
        expand(
            keys,
            &[b"namespace tag\0", namespace.as_bytes()],
            &mut tag[..],
        );
        Self {
            cipher: Aes256Gcm::new_from_slice(&encryption_key[..]).expect("32-byte AES-256 key"),
            tag,
            key_tags: Hkdf::from_prk(&tag_key[..]).expect("32 bytes is a valid HKDF-SHA256 key"),
        }
    }

    /// Where `key` is stored: the namespace's tag, then a keyed hash of `key`.
    fn disk_key(&self, key: &str) -> [u8; DISK_KEY_LEN] {
        let mut disk_key = [0; DISK_KEY_LEN];
        disk_key[..TAG_LEN].copy_from_slice(&self.tag);
        expand(&self.key_tags, &[key.as_bytes()], &mut disk_key[TAG_LEN..]);
        disk_key
    }

    /// The first and last disk key that the namespace can have.
    fn range(&self) -> ([u8; DISK_KEY_LEN], [u8; DISK_KEY_LEN]) {
        let (mut first, mut last) = ([0; DISK_KEY_LEN], [u8::MAX; DISK_KEY_LEN]);
        first[..TAG_LEN].copy_from_slice(&self.tag);
        last[..TAG_LEN].copy_from_slice(&self.tag);
        (first, last)
    }

    /// Encrypt an entry as `nonce | AES-256-GCM(format | entry) | tag`, where
    /// `entry` is `key length | key | value`, compressed if that makes it
    /// smaller. `disk_key` is authenticated, so entries can't be swapped.
    fn seal(&self, disk_key: &[u8; DISK_KEY_LEN], key: &str, value: &str) -> Vec<u8> {
        let mut plain = Vec::with_capacity(5 + key.len() + value.len());
        plain.push(RAW);
        plain.extend_from_slice(&(key.len() as u32).to_le_bytes());
        plain.extend_from_slice(key.as_bytes());
        plain.extend_from_slice(value.as_bytes());
        if plain.len() >= MIN_COMPRESS_LEN {
            let compressed = lz4_flex::block::compress_prepend_size(&plain[1..]);
            if compressed.len() + 1 < plain.len() {
                plain.clear();
                plain.push(LZ4);
                plain.extend_from_slice(&compressed);
            }
        }

        let nonce: [u8; NONCE_LEN] = rand::random();
        let body = self
            .cipher
            .encrypt(
                &nonce.into(),
                Payload {
                    msg: &plain,
                    aad: disk_key,
                },
            )
            .expect("an entry is far below the AES-GCM length limit");
        let mut sealed = Vec::with_capacity(NONCE_LEN + body.len());
        sealed.extend_from_slice(&nonce);
        sealed.extend_from_slice(&body);
        sealed
    }

    fn open(&self, disk_key: &[u8; DISK_KEY_LEN], sealed: &[u8]) -> Option<(String, String)> {
        let (nonce, body) = sealed.split_first_chunk::<NONCE_LEN>()?;
        let plain = self
            .cipher
            .decrypt(
                &(*nonce).into(),
                Payload {
                    msg: body,
                    aad: disk_key,
                },
            )
            .ok()?;
        let (format, entry) = plain.split_first()?;
        let decompressed;
        let entry = match *format {
            RAW => entry,
            LZ4 => {
                decompressed = lz4_flex::block::decompress_size_prepended(entry).ok()?;
                &decompressed
            },
            _ => return None,
        };
        let (key_len, entry) = entry.split_first_chunk::<4>()?;
        let (key, value) = entry.split_at_checked(u32::from_le_bytes(*key_len) as usize)?;
        Some((
            String::from_utf8(key.to_vec()).ok()?,
            String::from_utf8(value.to_vec()).ok()?,
        ))
    }
}

fn expand(keys: &Hkdf<Sha256>, info: &[&[u8]], output: &mut [u8]) {
    keys.expand_multi_info(info, output)
        .expect("at most 32 bytes is a valid HKDF-SHA256 output length");
}
