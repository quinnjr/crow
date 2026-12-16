/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The encrypted file of the HTTP disk cache: a map from cache keys to bytes,
//! which evicts the oldest entries when it grows past its maximum size.
//!
//! Each entry is encrypted with AES-256-GCM and stored under a keyed hash of its
//! key, so the file shows neither the URLs nor the responses. It does show how
//! many entries there are, their sizes, and the order they were stored in.

use std::collections::BTreeMap;
use std::path::Path;

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _};
use hkdf::Hkdf;
use log::{error, warn};
use redb::{
    CompactionMode, Database, Durability, ReadableDatabase, ReadableTable, ReadableTableMetadata,
    TableDefinition, TableError, WriteTransaction,
};
use rustc_hash::FxHashMap;
use sha2::Sha256;
use zeroize::Zeroizing;

use super::key::DATA_KEY_LEN;

const DISK_KEY_LEN: usize = 32;
type DiskKey = [u8; DISK_KEY_LEN];
const NONCE_LEN: usize = 12;
const SIZE_LEN: usize = 8;
/// Entries smaller than this are not worth compressing.
const MIN_COMPRESS_LEN: usize = 128;
const RAW: u8 = 0;
const LZ4: u8 = 1;

/// The pages redb may keep in memory. The memory cache in front of this one
/// holds what is in use, so a large cache (redb's default is 1 GiB) would only
/// hold it twice.
const CACHE_SIZE: usize = 4 * 1024 * 1024;
/// Hash of the key → `nonce | AES-256-GCM(format | value) | tag`.
const ENTRIES: TableDefinition<&DiskKey, &[u8]> = TableDefinition::new("entries");
/// Order of storing → `hash of the key | size on disk`, so that the oldest
/// entries can be evicted without decrypting anything.
const AGES: TableDefinition<u64, &[u8]> = TableDefinition::new("ages");

#[derive(Clone, Copy)]
struct Stored {
    age: u64,
    size: u64,
}

/// The cache's file, opened with its data key.
pub(crate) struct CacheStore {
    database: Database,
    cipher: Aes256Gcm,
    key_tags: Hkdf<Sha256>,
    entries: FxHashMap<DiskKey, Stored>,
    /// The hash of each entry's key, oldest first.
    ages: BTreeMap<u64, DiskKey>,
    size: u64,
    max_size: u64,
    next_age: u64,
    /// Whether changes were committed that are not synced to the disk.
    unsynced: bool,
}

impl CacheStore {
    /// Open the cache at `path`, creating it if there is none.
    ///
    /// The file is not repaired after a crash: that can take long for a large
    /// file, and a cache can start over instead ([`redb::DatabaseError::RepairAborted`]).
    pub(crate) fn open_database(path: &Path) -> Result<Database, redb::DatabaseError> {
        Database::builder()
            .set_cache_size(CACHE_SIZE)
            .set_repair_callback(|session| session.abort())
            .create(path)
    }

    /// The cache in `database`, encrypted with `data_key`. It holds at most
    /// `max_size` bytes of entries.
    pub(crate) fn new(
        database: Database,
        data_key: &[u8; DATA_KEY_LEN],
        max_size: u64,
    ) -> Result<Self, redb::Error> {
        let keys = Hkdf::<Sha256>::new(Some(b"satellite http cache v1"), data_key);
        let mut encryption_key = Zeroizing::new([0; 32]);
        expand(&keys, b"entry encryption", &mut encryption_key[..]);
        let mut tag_key = Zeroizing::new([0; 32]);
        expand(&keys, b"key tags", &mut tag_key[..]);

        let mut store = Self {
            database,
            cipher: Aes256Gcm::new_from_slice(&encryption_key[..]).expect("32-byte AES-256 key"),
            key_tags: Hkdf::from_prk(&tag_key[..]).expect("32 bytes is a valid HKDF-SHA256 key"),
            entries: FxHashMap::default(),
            ages: BTreeMap::new(),
            size: 0,
            max_size,
            next_age: 0,
            unsynced: false,
        };
        if !store.load()? {
            error!("Clearing the disk cache because its index is corrupt");
            store.clear()?;
        }
        // The maximum size may have been lowered since the last session.
        store.evict()?;
        Ok(store)
    }

    /// Read the index of the entries. Returns `false` if it is corrupt.
    fn load(&mut self) -> Result<bool, redb::Error> {
        let transaction = self.database.begin_read()?;
        let (ages, entries) = match (
            transaction.open_table(AGES),
            transaction.open_table(ENTRIES),
        ) {
            (Ok(ages), Ok(entries)) => (ages, entries),
            // Nothing has been stored yet.
            (Err(TableError::TableDoesNotExist(_)), Err(TableError::TableDoesNotExist(_))) => {
                return Ok(true);
            },
            (Err(TableError::TableDoesNotExist(_)), _) |
            (_, Err(TableError::TableDoesNotExist(_))) => return Ok(false),
            (Err(error), _) | (_, Err(error)) => return Err(error.into()),
        };
        for row in ages.iter()? {
            let (age, value) = row?;
            let Some((disk_key, size)) = value.value().split_first_chunk::<DISK_KEY_LEN>() else {
                return Ok(false);
            };
            let Ok(size) = <[u8; SIZE_LEN]>::try_from(size) else {
                return Ok(false);
            };
            let stored = Stored {
                age: age.value(),
                size: u64::from_le_bytes(size),
            };
            if self.entries.insert(*disk_key, stored).is_some() {
                return Ok(false);
            }
            self.ages.insert(stored.age, *disk_key);
            self.size = self.size.saturating_add(stored.size);
            // No age is left for the next entry. Only a damaged file gets here.
            let Some(next_age) = stored.age.checked_add(1) else {
                return Ok(false);
            };
            self.next_age = next_age;
        }
        Ok(entries.len()? == self.entries.len() as u64)
    }

    /// How many bytes the entries take on disk.
    #[cfg(test)]
    pub(crate) fn size(&self) -> u64 {
        self.size
    }

    #[cfg(feature = "test-util")]
    pub(crate) fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(&self.disk_key(key))
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Remove the entry for `key` and return its value, if there is one.
    pub(crate) fn take(&mut self, key: &str) -> Result<Option<Vec<u8>>, redb::Error> {
        let disk_key = self.disk_key(key);
        let Some(stored) = self.entries.get(&disk_key).copied() else {
            return Ok(None);
        };
        let transaction = self.begin_write()?;
        let sealed = {
            let mut entries = transaction.open_table(ENTRIES)?;
            let sealed = entries
                .remove(&disk_key)?
                .map(|sealed| sealed.value().to_vec());
            transaction.open_table(AGES)?.remove(stored.age)?;
            sealed
        };
        self.commit(transaction)?;
        self.forget(&disk_key);

        let value = sealed.and_then(|sealed| self.open(&disk_key, &sealed));
        if value.is_none() {
            warn!("Dropping a disk cache entry that can't be decrypted");
        }
        Ok(value)
    }

    /// Store `value` for `key`, replacing what was there, then evict the oldest
    /// entries until the cache is within its maximum size. A value that would not
    /// fit even alone is not stored, and the older one is removed.
    pub(crate) fn put(&mut self, key: &str, value: &[u8]) -> Result<(), redb::Error> {
        let disk_key = self.disk_key(key);
        let sealed = self.seal(&disk_key, value);
        let size = sealed.len() as u64;
        let fits = size <= self.max_size;
        let old = self.entries.get(&disk_key).copied();
        let age = self.next_age;

        let transaction = self.begin_write()?;
        {
            let mut entries = transaction.open_table(ENTRIES)?;
            let mut ages = transaction.open_table(AGES)?;
            if let Some(old) = old {
                ages.remove(old.age)?;
            }
            if fits {
                entries.insert(&disk_key, &sealed[..])?;
                let mut index = Vec::with_capacity(DISK_KEY_LEN + SIZE_LEN);
                index.extend_from_slice(&disk_key);
                index.extend_from_slice(&size.to_le_bytes());
                ages.insert(age, &index[..])?;
            } else {
                entries.remove(&disk_key)?;
            }
        }
        let victims = self.victims(Some(&disk_key), if fits { size } else { 0 });
        remove_entries(&transaction, &victims)?;
        self.commit(transaction)?;

        self.forget(&disk_key);
        for (victim, _) in &victims {
            self.forget(victim);
        }
        if fits {
            self.entries.insert(disk_key, Stored { age, size });
            self.ages.insert(age, disk_key);
            self.size += size;
            self.next_age += 1;
        }
        Ok(())
    }

    /// Remove every entry, and shrink the file.
    pub(crate) fn clear(&mut self) -> Result<(), redb::Error> {
        let mut transaction = self.database.begin_write()?;
        transaction.set_quick_repair(true);
        transaction.delete_table(ENTRIES)?;
        transaction.delete_table(AGES)?;
        transaction.commit()?;
        self.unsynced = false;
        self.entries.clear();
        self.ages.clear();
        self.size = 0;
        if let Err(error) = self.database.compact(CompactionMode::Maximum) {
            warn!("Could not shrink the disk cache: {error}");
        }
        Ok(())
    }

    /// Remove the entries for `keys`.
    pub(crate) fn remove<'a>(
        &mut self,
        keys: impl Iterator<Item = &'a str>,
    ) -> Result<(), redb::Error> {
        let victims: Vec<_> = keys
            .filter_map(|key| {
                let disk_key = self.disk_key(key);
                Some((disk_key, self.entries.get(&disk_key)?.age))
            })
            .collect();
        self.remove_victims(&victims)
    }

    /// Evict the oldest entries until the cache is within its maximum size.
    fn evict(&mut self) -> Result<(), redb::Error> {
        let victims = self.victims(None, 0);
        self.remove_victims(&victims)
    }

    fn remove_victims(&mut self, victims: &[(DiskKey, u64)]) -> Result<(), redb::Error> {
        if victims.is_empty() {
            return Ok(());
        }
        let transaction = self.begin_write()?;
        remove_entries(&transaction, victims)?;
        self.commit(transaction)?;
        for (victim, _) in victims {
            self.forget(victim);
        }
        Ok(())
    }

    /// The oldest entries to evict, with their ages, so that the cache fits once
    /// the entry at `replaced` is removed and `added` bytes stored.
    fn victims(&self, replaced: Option<&DiskKey>, added: u64) -> Vec<(DiskKey, u64)> {
        let replaced_size = replaced
            .and_then(|disk_key| self.entries.get(disk_key))
            .map_or(0, |stored| stored.size);
        let mut size = self
            .size
            .saturating_sub(replaced_size)
            .saturating_add(added);
        let mut victims = vec![];
        for (age, disk_key) in &self.ages {
            if size <= self.max_size {
                break;
            }
            if Some(disk_key) == replaced {
                continue;
            }
            size = size.saturating_sub(self.entries[disk_key].size);
            victims.push((*disk_key, *age));
        }
        victims
    }

    fn forget(&mut self, disk_key: &DiskKey) {
        if let Some(stored) = self.entries.remove(disk_key) {
            self.ages.remove(&stored.age);
            self.size = self.size.saturating_sub(stored.size);
        }
    }

    /// Whether there are changes that [`CacheStore::sync`] has yet to write.
    pub(crate) fn is_unsynced(&self) -> bool {
        self.unsynced
    }

    /// Write the changes committed so far to the disk. This saves what redb needs
    /// to recover at once, so after a crash it doesn't walk the whole file.
    pub(crate) fn sync(&mut self) -> Result<(), redb::Error> {
        if !self.unsynced {
            return Ok(());
        }
        let mut transaction = self.database.begin_write()?;
        transaction.set_quick_repair(true);
        transaction.commit()?;
        self.unsynced = false;
        Ok(())
    }

    /// A transaction that is not synced to the disk until [`CacheStore::sync`].
    fn begin_write(&self) -> Result<WriteTransaction, redb::Error> {
        let mut transaction = self.database.begin_write()?;
        transaction.set_durability(Durability::None)?;
        Ok(transaction)
    }

    fn commit(&mut self, transaction: WriteTransaction) -> Result<(), redb::Error> {
        transaction.commit()?;
        self.unsynced = true;
        Ok(())
    }

    /// Where the entry for `key` is stored.
    pub(super) fn disk_key(&self, key: &str) -> DiskKey {
        let mut disk_key = [0; DISK_KEY_LEN];
        expand(&self.key_tags, key.as_bytes(), &mut disk_key);
        disk_key
    }

    /// Encrypt `value` as `nonce | AES-256-GCM(format | value) | tag`, compressed if
    /// that makes it smaller. `disk_key` is authenticated, so entries can't be
    /// swapped.
    fn seal(&self, disk_key: &DiskKey, value: &[u8]) -> Vec<u8> {
        let mut plain = Vec::with_capacity(1 + value.len());
        let compressed = (value.len() >= MIN_COMPRESS_LEN)
            .then(|| lz4_flex::block::compress_prepend_size(value))
            .filter(|compressed| compressed.len() < value.len());
        match compressed {
            Some(compressed) => {
                plain.push(LZ4);
                plain.extend_from_slice(&compressed);
            },
            None => {
                plain.push(RAW);
                plain.extend_from_slice(value);
            },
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
            .expect("a cached response is far below the AES-GCM length limit");
        let mut sealed = Vec::with_capacity(NONCE_LEN + body.len());
        sealed.extend_from_slice(&nonce);
        sealed.extend_from_slice(&body);
        sealed
    }

    fn open(&self, disk_key: &DiskKey, sealed: &[u8]) -> Option<Vec<u8>> {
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
        let (format, value) = plain.split_first()?;
        match *format {
            RAW => Some(value.to_vec()),
            LZ4 => lz4_flex::block::decompress_size_prepended(value).ok(),
            _ => None,
        }
    }
}

impl Drop for CacheStore {
    fn drop(&mut self) {
        // After a panic the file is damaged, and redb may panic again, which would end
        // the process.
        if std::thread::panicking() {
            return;
        }
        if let Err(error) = self.sync() {
            warn!("Could not sync the disk cache: {error}");
        }
    }
}

fn remove_entries(
    transaction: &WriteTransaction,
    victims: &[(DiskKey, u64)],
) -> Result<(), redb::Error> {
    if victims.is_empty() {
        return Ok(());
    }
    let mut entries = transaction.open_table(ENTRIES)?;
    let mut ages = transaction.open_table(AGES)?;
    for (disk_key, age) in victims {
        entries.remove(disk_key)?;
        ages.remove(*age)?;
    }
    Ok(())
}

fn expand(keys: &Hkdf<Sha256>, info: &[u8], output: &mut [u8]) {
    keys.expand(info, output)
        .expect("at most 32 bytes is a valid HKDF-SHA256 output length");
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// What a value of `len` bytes that doesn't compress takes on disk.
    const fn sealed_len(len: u64) -> u64 {
        NONCE_LEN as u64 + 1 + len + 16
    }

    fn open(path: &Path, key: &[u8; DATA_KEY_LEN], max_size: u64) -> CacheStore {
        CacheStore::new(CacheStore::open_database(path).unwrap(), key, max_size).unwrap()
    }

    fn setup() -> (tempfile::TempDir, PathBuf, [u8; DATA_KEY_LEN]) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.redb");
        (dir, path, rand::random())
    }

    /// 100 bytes that don't compress.
    fn value() -> Vec<u8> {
        (0..100).map(|_| rand::random()).collect()
    }

    #[test]
    fn take_returns_a_stored_value_once() {
        let (_dir, path, key) = setup();
        let mut store = open(&path, &key, 1000);
        let value = value();
        store.put("https://example.com/", &value).unwrap();
        assert_eq!(store.take("https://example.com/other").unwrap(), None);
        assert_eq!(store.take("https://example.com/").unwrap(), Some(value));
        assert_eq!(store.take("https://example.com/").unwrap(), None);
        assert_eq!((store.len(), store.size()), (0, 0));
    }

    #[test]
    fn nothing_is_readable_on_disk() {
        let (_dir, path, key) = setup();
        let url = "https://secret.example/private-page";
        let body = b"a secret response body that would compress well. ".repeat(10);
        drop({
            let mut store = open(&path, &key, 100_000);
            store.put(url, &body).unwrap();
            store
        });
        let file = std::fs::read(&path).unwrap();
        for needle in [url.as_bytes(), b"secret", &body[..16]] {
            assert!(!file.windows(needle.len()).any(|window| window == needle));
        }
        let mut store = open(&path, &key, 100_000);
        // It was stored compressed.
        assert!(store.size() < body.len() as u64 / 2);
        assert_eq!(store.take(url).unwrap(), Some(body));
    }

    #[test]
    fn entries_and_their_order_last_across_sessions() {
        let (_dir, path, key) = setup();
        let (a, b) = (value(), value());
        {
            let mut store = open(&path, &key, 1000);
            store.put("a", &a).unwrap();
            store.put("b", &b).unwrap();
        }
        // Room for one entry: the older one goes.
        let mut store = open(&path, &key, sealed_len(100));
        assert_eq!(store.len(), 1);
        assert_eq!(store.take("a").unwrap(), None);
        assert_eq!(store.take("b").unwrap(), Some(b));
    }

    #[test]
    fn a_crash_keeps_what_was_synced() {
        let (dir, path, key) = setup();
        let a = value();
        let mut store = open(&path, &key, 1000);
        store.put("a", &a).unwrap();
        store.sync().unwrap();
        store.put("b", &value()).unwrap();
        // A copy of the file while it is open is what a crash leaves behind.
        let copy = dir.path().join("copy.redb");
        std::fs::copy(&path, &copy).unwrap();
        drop(store);
        let mut store = open(&copy, &key, 1000);
        assert_eq!(store.take("a").unwrap(), Some(a));
        // What was not synced is lost, but does no harm.
        assert_eq!(store.take("b").unwrap(), None);
    }

    #[test]
    fn the_oldest_entries_are_evicted_first() {
        let (_dir, path, key) = setup();
        let mut store = open(&path, &key, 2 * sealed_len(100));
        for name in ["a", "b", "c"] {
            store.put(name, &value()).unwrap();
        }
        assert_eq!(store.size(), 2 * sealed_len(100));
        assert_eq!(store.take("a").unwrap(), None);
        assert!(store.take("b").unwrap().is_some());
        assert!(store.take("c").unwrap().is_some());
    }

    #[test]
    fn storing_a_key_again_replaces_it_and_makes_it_the_newest() {
        let (_dir, path, key) = setup();
        let mut store = open(&path, &key, 2 * sealed_len(100));
        store.put("a", &value()).unwrap();
        store.put("b", &value()).unwrap();
        let newer = value();
        // A full cache evicts nothing to replace an entry of the same size.
        store.put("a", &newer).unwrap();
        assert_eq!((store.len(), store.size()), (2, 2 * sealed_len(100)));
        store.put("c", &value()).unwrap();
        assert_eq!(store.take("b").unwrap(), None);
        assert_eq!(store.take("a").unwrap(), Some(newer));
    }

    #[test]
    fn a_value_larger_than_the_cache_only_removes_its_older_value() {
        let (_dir, path, key) = setup();
        let mut store = open(&path, &key, 2 * sealed_len(100));
        store.put("a", &value()).unwrap();
        store.put("b", &value()).unwrap();
        let huge: Vec<u8> = (0..1000).map(|_| rand::random()).collect();
        store.put("a", &huge).unwrap();
        assert_eq!(store.take("a").unwrap(), None);
        assert!(store.take("b").unwrap().is_some());
        assert_eq!(store.size(), 0);
    }

    #[test]
    fn entries_under_another_key_are_not_found() {
        let (_dir, path, key) = setup();
        open(&path, &key, 1000).put("a", &value()).unwrap();
        let mut store = open(&path, &rand::random(), 1000);
        // The other key hashes "a" elsewhere, so it is not found at all.
        assert_eq!(store.take("a").unwrap(), None);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn swapped_entries_are_rejected() {
        let (_dir, path, key) = setup();
        let a = value();
        let mut store = open(&path, &key, 1000);
        store.put("a", &a).unwrap();
        store.put("b", &value()).unwrap();
        let (disk_a, disk_b) = (store.disk_key("a"), store.disk_key("b"));
        let transaction = store.database.begin_write().unwrap();
        {
            let mut entries = transaction.open_table(ENTRIES).unwrap();
            let sealed_a = entries.get(&disk_a).unwrap().unwrap().value().to_vec();
            entries.insert(&disk_b, &sealed_a[..]).unwrap();
        }
        transaction.commit().unwrap();
        assert_eq!(store.take("b").unwrap(), None);
        assert_eq!(store.take("a").unwrap(), Some(a));
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn a_corrupt_index_empties_the_cache() {
        let (_dir, path, key) = setup();
        for corrupt in [&b"short"[..], &[0; DISK_KEY_LEN + SIZE_LEN]] {
            {
                let mut store = open(&path, &key, 1000);
                store.put("a", &value()).unwrap();
                let transaction = store.database.begin_write().unwrap();
                transaction
                    .open_table(AGES)
                    .unwrap()
                    .insert(u64::MAX, corrupt)
                    .unwrap();
                transaction.commit().unwrap();
            }
            let mut store = open(&path, &key, 1000);
            assert_eq!((store.len(), store.size()), (0, 0));
            assert_eq!(store.take("a").unwrap(), None);
        }
    }

    #[test]
    fn clear_removes_everything_and_shrinks_the_file() {
        let (_dir, path, key) = setup();
        let mut store = open(&path, &key, 10_000_000);
        for index in 0..200 {
            let value: Vec<u8> = (0..10_000).map(|_| rand::random()).collect();
            store.put(&index.to_string(), &value).unwrap();
        }
        let full = std::fs::metadata(&path).unwrap().len();
        store.clear().unwrap();
        assert_eq!((store.len(), store.size()), (0, 0));
        assert!(std::fs::metadata(&path).unwrap().len() < full / 10);
        drop(store);
        assert_eq!(open(&path, &key, 10_000_000).len(), 0);
    }
}
