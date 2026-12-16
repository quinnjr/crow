/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An IndexedDB engine on redb, encrypted at rest ([`backend`]).
//!
//! Every database is one file, `indexeddb.redb`, in the database's directory.
//! It holds:
//!
//! - the version and the next id to hand out ([`META`]);
//! - the object stores by name ([`STORES`]) and their indexes ([`INDEXES`]);
//! - every record, under its store's id and its key ([`RECORDS`]);
//! - every index entry, under its index's id, its index key and the primary key
//!   of its record ([`INDEX_ENTRIES`]).
//!
//! Keys are encoded so that their bytes sort as IndexedDB orders them
//! ([`encoding`]), so ranges and cursors are ranges of the tables.
//!
//! The changes of a read/write transaction, its key generators included, are
//! kept aside until it commits, and then written in one redb transaction, so an
//! aborted transaction leaves nothing behind. An upgrade transaction is
//! exclusive, and may change the schema: it writes as it goes, and an abort
//! goes back to a savepoint taken when it began. A database that is closed
//! before the upgrade ends is left as a crash would leave it, so it opens again
//! as it was before the upgrade.
//!
//! The engine keeps the key generators. Script generates the keys that go in
//! the values, from the number it last saw, so a put checks that its key is the
//! one the generator gives, and otherwise has script repeat it.
//!
//! An index made by an upgrade transaction is filled in for the records the
//! store has already: script finds their keys in it
//! ([`AsyncSchemaOperation::IndexBackfill`]), because that needs the values,
//! and the engine adds them ([`AsyncSchemaOperation::PopulateIndex`]).

mod backend;
mod key;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fmt, io};

use keyring_core::CredentialStore;
use log::warn;
use redb::{
    Database, Durability, ReadTransaction, ReadableDatabase, ReadableTable, Savepoint, Table,
    TableDefinition, TableHandle, WriteTransaction,
};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use self::backend::EncryptedBackend;
pub use self::key::delete_key;
use super::encoding;
use crate::base::threadpool::ThreadPool;
use crate::malloc_size_of::{MallocSizeOf, MallocSizeOfOps};
use crate::net::cookie_jar_crypto::{JarCryptoError, set_aside};
use crate::profile_traits::generic_callback::GenericCallback;
use crate::storage::indexeddb::engines::{KvsEngine, KvsOperation, KvsTransaction};
use crate::storage_traits::indexeddb::{
    AsyncOperation, AsyncReadOnlyOperation, AsyncReadWriteOperation, AsyncSchemaOperation,
    BackendError, BackendResult, CreateObjectResult, IndexBackfill, IndexKeys, IndexedDBIndex,
    IndexedDBKeyRange, IndexedDBKeyType, IndexedDBRecord, IndexedDBTxnMode, KeyPath,
    PopulateIndexResult, PutItemResult, RecordIndexKeys,
};

/// The name of a database's file in its directory.
const STORE_FILE: &str = "indexeddb.redb";
const CACHE_SIZE: usize = 4 * 1024 * 1024;

const META: TableDefinition<&str, u64> = TableDefinition::new("meta");
const STORES: TableDefinition<&str, &[u8]> = TableDefinition::new("stores");
const INDEXES: TableDefinition<(u64, &str), &[u8]> = TableDefinition::new("indexes");
const RECORDS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("records");
const INDEX_ENTRIES: TableDefinition<&[u8], &[u8]> = TableDefinition::new("index_entries");

const VERSION: &str = "version";
const NEXT_ID: &str = "next_id";

/// The last key a key generator gives, 2^53.
/// <https://w3c.github.io/IndexedDB/#key-generator-construct>
const LAST_GENERATED_KEY: i64 = 1 << 53;

#[derive(Debug)]
pub enum RedbEngineError {
    Database(redb::Error),
    Key(JarCryptoError),
    Io(io::Error),
    StoreNotFound,
    StoreExists,
    IndexNotFound,
    /// A stored value that can't be decoded.
    Corrupt,
}

impl fmt::Display for RedbEngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::Key(error) => write!(formatter, "key error: {error:?}"),
            Self::Io(error) => write!(formatter, "i/o error: {error}"),
            Self::StoreNotFound => formatter.write_str("object store not found"),
            Self::StoreExists => formatter.write_str("object store already exists"),
            Self::IndexNotFound => formatter.write_str("index not found"),
            Self::Corrupt => formatter.write_str("corrupt record"),
        }
    }
}

impl std::error::Error for RedbEngineError {}

macro_rules! from_redb_errors {
    ($($error:ty),*) => {
        $(
            impl From<$error> for RedbEngineError {
                fn from(error: $error) -> Self {
                    Self::Database(error.into())
                }
            }
        )*
    };
}

from_redb_errors!(
    redb::Error,
    redb::DatabaseError,
    redb::TransactionError,
    redb::TableError,
    redb::StorageError,
    redb::CommitError,
    redb::SavepointError,
    redb::SetDurabilityError
);

impl RedbEngineError {
    fn io_error(&self) -> Option<&io::Error> {
        match self {
            Self::Database(redb::Error::Io(error)) | Self::Io(error) => Some(error),
            _ => None,
        }
    }

    /// Whether the database can never be read: it is damaged, or was encrypted
    /// with a key that is gone.
    fn is_permanent(&self) -> bool {
        match self {
            Self::Database(
                redb::Error::Corrupted(_) |
                redb::Error::UpgradeRequired(_) |
                redb::Error::RepairAborted,
            ) => true,
            Self::Key(error) => !error.is_transient(),
            _ => self.io_error().is_some_and(|error| {
                matches!(
                    error.kind(),
                    io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                )
            }),
        }
    }
}

impl From<RedbEngineError> for BackendError {
    fn from(error: RedbEngineError) -> Self {
        let full = error.io_error().is_some_and(|error| {
            matches!(
                error.kind(),
                io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
            )
        });
        match error {
            _ if full => BackendError::QuotaExceeded,
            RedbEngineError::StoreNotFound => BackendError::StoreNotFound,
            error => BackendError::DbErr(error.to_string()),
        }
    }
}

type Result<T, E = RedbEngineError> = std::result::Result<T, E>;

#[derive(Debug, Deserialize, Serialize)]
struct StoreMeta {
    id: u64,
    key_path: Option<KeyPath>,
    /// The current number of the store's key generator, if it has one.
    key_generator: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize)]
struct IndexMeta {
    id: u64,
    key_path: KeyPath,
    unique: bool,
    multi_entry: bool,
}

/// A record as stored: its value, and the index entries made for it, so they
/// can be removed with it.
#[derive(Debug, Deserialize, Serialize)]
struct StoredRecord {
    value: Vec<u8>,
    index_entries: Vec<Vec<u8>>,
}

fn decode<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T> {
    postcard::from_bytes(bytes).map_err(|_| RedbEngineError::Corrupt)
}

fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    postcard::to_stdvec(value).expect("serializing to a vector can't fail")
}

/// The key in [`RECORDS`] of the record of store `store` under `key`.
fn record_key(store: u64, key: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + key.len());
    bytes.extend_from_slice(&store.to_be_bytes());
    bytes.extend_from_slice(key);
    bytes
}

/// The key in [`INDEX_ENTRIES`] of the entry of index `index` for `index_key`
/// and the record under `primary_key`.
///
/// The index key is escaped (a zero byte becomes `00 FF`) and ends with
/// `00 00`, so entries sort by index key, then by primary key.
fn index_entry_key(index: u64, index_key: &[u8], primary_key: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + index_key.len() + 2 + primary_key.len());
    bytes.extend_from_slice(&index.to_be_bytes());
    escape_into(index_key, &mut bytes);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(primary_key);
    bytes
}

fn escape_into(bytes: &[u8], out: &mut Vec<u8>) {
    for byte in bytes {
        out.push(*byte);
        if *byte == 0 {
            out.push(0xff);
        }
    }
}

/// The index key and primary key of an entry of [`INDEX_ENTRIES`], without its
/// index's id.
fn split_index_entry(entry: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let mut index_key = Vec::new();
    let mut position = 0;
    loop {
        match (entry.get(position)?, entry.get(position + 1)) {
            (0, Some(0)) => return Some((index_key, &entry[position + 2..])),
            (0, Some(0xff)) => {
                index_key.push(0);
                position += 2;
            },
            (0, _) => return None,
            (byte, _) => {
                index_key.push(*byte);
                position += 1;
            },
        }
    }
}

/// Where an encoded key falls with respect to a range.
#[derive(PartialEq)]
enum Place {
    Below,
    Inside,
    Above,
}

struct EncodedRange {
    lower: Option<Vec<u8>>,
    upper: Option<Vec<u8>>,
    lower_open: bool,
    upper_open: bool,
}

impl EncodedRange {
    fn new(range: &IndexedDBKeyRange) -> Self {
        Self {
            lower: range.lower.as_ref().map(encoding::serialize),
            upper: range.upper.as_ref().map(encoding::serialize),
            lower_open: range.lower_open,
            upper_open: range.upper_open,
        }
    }

    fn place(&self, key: &[u8]) -> Place {
        if let Some(lower) = &self.lower &&
            (key < lower.as_slice() || (self.lower_open && key == lower.as_slice()))
        {
            return Place::Below;
        }
        if let Some(upper) = &self.upper &&
            (key > upper.as_slice() || (self.upper_open && key == upper.as_slice()))
        {
            return Place::Above;
        }
        Place::Inside
    }
}

/// The writes of a read/write transaction that did not commit yet: for each
/// key of [`RECORDS`] and [`INDEX_ENTRIES`], its new value, or `None` if it is
/// removed.
///
/// It also holds the current number of the key generator of each store whose
/// generator the transaction moved.
#[derive(Default)]
struct Pending {
    records: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    index_entries: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    key_generators: BTreeMap<String, i64>,
}

impl Pending {
    fn size(&self) -> usize {
        let writes: usize = [&self.records, &self.index_entries]
            .iter()
            .flat_map(|map| map.iter())
            .map(|(key, value)| key.len() + value.as_ref().map_or(0, Vec::len))
            .sum();
        writes +
            self.key_generators
                .keys()
                .map(|name| name.len() + 8)
                .sum::<usize>()
    }

    fn is_empty(&self) -> bool {
        self.records.is_empty() && self.index_entries.is_empty() && self.key_generators.is_empty()
    }
}

/// Walk the entries of `table` from `start` on, with `pending` written over
/// them, in order, until `visit` breaks.
fn walk(
    read: &ReadTransaction,
    table: TableDefinition<&[u8], &[u8]>,
    pending: Option<&BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    start: &[u8],
    mut visit: impl FnMut(&[u8], &[u8]) -> Result<ControlFlow<()>>,
) -> Result<()> {
    let table = read.open_table(table)?;
    let mut committed = table.range(start..)?.peekable();
    let empty = BTreeMap::new();
    let mut pending = pending
        .unwrap_or(&empty)
        .range::<[u8], _>((std::ops::Bound::Included(start), std::ops::Bound::Unbounded))
        .peekable();
    loop {
        let next_committed = match committed.peek() {
            Some(Ok((key, _))) => Some(key.value().to_vec()),
            Some(Err(_)) => {
                if let Some(Err(error)) = committed.next() {
                    return Err(error.into());
                }
                None
            },
            None => None,
        };
        let next_pending = pending.peek().map(|(key, _)| key.as_slice());
        let flow = match (next_committed.as_deref(), next_pending) {
            (None, None) => return Ok(()),
            (Some(committed_key), Some(pending_key)) if pending_key <= committed_key => {
                if pending_key == committed_key {
                    committed.next();
                }
                let (key, value) = pending.next().expect("peeked");
                match value {
                    Some(value) => visit(key, value)?,
                    None => ControlFlow::Continue(()),
                }
            },
            (None, Some(_)) => {
                let (key, value) = pending.next().expect("peeked");
                match value {
                    Some(value) => visit(key, value)?,
                    None => ControlFlow::Continue(()),
                }
            },
            (Some(_), _) => {
                let (key, value) = committed.next().expect("peeked")?;
                visit(key.value(), value.value())?
            },
        };
        if flow.is_break() {
            return Ok(());
        }
    }
}

/// The value of `key` in `table`, with `pending` written over it.
fn lookup(
    read: &ReadTransaction,
    table: TableDefinition<&[u8], &[u8]>,
    pending: Option<&BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    key: &[u8],
) -> Result<Option<Vec<u8>>> {
    if let Some(value) = pending.and_then(|pending| pending.get(key)) {
        return Ok(value.clone());
    }
    Ok(read
        .open_table(table)?
        .get(key)?
        .map(|value| value.value().to_vec()))
}

/// What a transaction sees: what is committed, and its own writes.
struct View<'a> {
    read: ReadTransaction,
    pending: Option<&'a Pending>,
}

impl View<'_> {
    fn store(&self, name: &str) -> Result<StoreMeta> {
        let stores = self.read.open_table(STORES)?;
        let meta = stores.get(name)?.ok_or(RedbEngineError::StoreNotFound)?;
        decode(meta.value())
    }

    fn index(&self, store: u64, name: &str) -> Result<Option<IndexMeta>> {
        let indexes = self.read.open_table(INDEXES)?;
        let meta = indexes.get((store, name))?;
        meta.map(|meta| decode(meta.value())).transpose()
    }

    fn record(&self, store: u64, key: &[u8]) -> Result<Option<StoredRecord>> {
        lookup(
            &self.read,
            RECORDS,
            self.pending.map(|pending| &pending.records),
            &record_key(store, key),
        )?
        .map(|bytes| decode(&bytes))
        .transpose()
    }

    /// Visit the keys and records of store `store` in `range`, in order.
    fn records(
        &self,
        store: u64,
        range: &IndexedDBKeyRange,
        mut visit: impl FnMut(&[u8], StoredRecord) -> ControlFlow<()>,
    ) -> Result<()> {
        let range = EncodedRange::new(range);
        let start = record_key(store, range.lower.as_deref().unwrap_or_default());
        let prefix = store.to_be_bytes();
        walk(
            &self.read,
            RECORDS,
            self.pending.map(|pending| &pending.records),
            &start,
            |entry, value| {
                let Some(key) = entry.strip_prefix(&prefix[..]) else {
                    return Ok(ControlFlow::Break(()));
                };
                Ok(match range.place(key) {
                    Place::Below => ControlFlow::Continue(()),
                    Place::Above => ControlFlow::Break(()),
                    Place::Inside => visit(key, decode(value)?),
                })
            },
        )
    }

    /// Visit the index keys and primary keys of the entries of index `index`
    /// whose index key is in `range`, in order.
    fn index_entries(
        &self,
        index: u64,
        range: &IndexedDBKeyRange,
        mut visit: impl FnMut(Vec<u8>, &[u8]) -> Result<ControlFlow<()>>,
    ) -> Result<()> {
        let range = EncodedRange::new(range);
        let prefix = index.to_be_bytes();
        let mut start = prefix.to_vec();
        if let Some(lower) = &range.lower {
            escape_into(lower, &mut start);
        }
        walk(
            &self.read,
            INDEX_ENTRIES,
            self.pending.map(|pending| &pending.index_entries),
            &start,
            |entry, _| {
                let Some(entry) = entry.strip_prefix(&prefix[..]) else {
                    return Ok(ControlFlow::Break(()));
                };
                let (index_key, primary_key) =
                    split_index_entry(entry).ok_or(RedbEngineError::Corrupt)?;
                match range.place(&index_key) {
                    Place::Below => Ok(ControlFlow::Continue(())),
                    Place::Above => Ok(ControlFlow::Break(())),
                    Place::Inside => visit(index_key, primary_key),
                }
            },
        )
    }

    /// The primary key of a record, other than `primary_key`, that has
    /// `index_key` in index `index`.
    fn index_holder(
        &self,
        index: u64,
        index_key: &[u8],
        primary_key: &[u8],
    ) -> Result<Option<Vec<u8>>> {
        let mut holder = None;
        let only = IndexedDBKeyRange::only(
            encoding::deserialize(index_key).ok_or(RedbEngineError::Corrupt)?,
        );
        self.index_entries(index, &only, |_, other| {
            if other != primary_key {
                holder = Some(other.to_vec());
                return Ok(ControlFlow::Break(()));
            }
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(holder)
    }
}

/// The records of a store that an index made by the upgrade under way has not
/// been filled in for yet, by their primary keys.
struct Backfill {
    store: u64,
    records: BTreeSet<Vec<u8>>,
}

struct Shared {
    database: Database,
    /// The writes of read/write transactions that did not commit yet.
    pending: Mutex<FxHashMap<u64, Pending>>,
    /// Where an upgrade transaction that is under way began.
    upgrade: Mutex<Option<Savepoint>>,
    upgrading: AtomicBool,
    /// The indexes the upgrade under way made, by id, and the records they
    /// still have to be filled in for.
    backfills: Mutex<FxHashMap<u64, Backfill>>,
    /// Makes the storage below `database` refuse every write from now on.
    refuse_writes: Arc<AtomicBool>,
}

impl Drop for Shared {
    /// redb makes what was committed without durability durable when it closes
    /// a database, which would keep a part of an upgrade that never committed.
    /// With its writes refused it leaves the file as a crash would, and the
    /// next open goes back to before the upgrade.
    fn drop(&mut self) {
        if self.upgrading.load(Ordering::SeqCst) {
            self.refuse_writes.store(true, Ordering::SeqCst);
        }
    }
}

impl Shared {
    fn view<'a>(&self, pending: Option<&'a Pending>) -> Result<View<'a>> {
        Ok(View {
            read: self.database.begin_read()?,
            pending,
        })
    }

    /// A write transaction. While an upgrade is under way, nothing is made
    /// durable until it commits: a crash then goes back to before it began.
    fn begin_write(&self) -> Result<WriteTransaction> {
        let mut transaction = self.database.begin_write()?;
        if self.upgrading.load(Ordering::SeqCst) {
            transaction.set_durability(Durability::None)?;
        } else {
            transaction.set_two_phase_commit(true);
            transaction.set_quick_repair(true);
        }
        Ok(transaction)
    }

    fn apply(&self, pending: Pending) -> Result<()> {
        if pending.is_empty() {
            return Ok(());
        }
        let transaction = self.begin_write()?;
        {
            let mut stores = transaction.open_table(STORES)?;
            for (name, current_number) in pending.key_generators {
                let meta: Option<StoreMeta> = stores
                    .get(name.as_str())?
                    .map(|meta| decode(meta.value()))
                    .transpose()?;
                // Another transaction may have moved it further since.
                if let Some(mut meta) = meta &&
                    meta.key_generator
                        .is_some_and(|current| current < current_number)
                {
                    meta.key_generator = Some(current_number);
                    stores.insert(name.as_str(), encode(&meta).as_slice())?;
                }
            }
        }
        for (definition, writes) in [
            (RECORDS, pending.records),
            (INDEX_ENTRIES, pending.index_entries),
        ] {
            let mut table = transaction.open_table(definition)?;
            for (key, value) in writes {
                match value {
                    Some(value) => {
                        table.insert(key.as_slice(), value.as_slice())?;
                    },
                    None => {
                        table.remove(key.as_slice())?;
                    },
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    fn update_store(&self, name: &str, update: impl FnOnce(&mut StoreMeta)) -> Result<()> {
        let transaction = self.begin_write()?;
        {
            let mut stores = transaction.open_table(STORES)?;
            let mut meta: StoreMeta = {
                let meta = stores.get(name)?.ok_or(RedbEngineError::StoreNotFound)?;
                decode(meta.value())?
            };
            update(&mut meta);
            stores.insert(name, encode(&meta).as_slice())?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn next_id(transaction: &WriteTransaction) -> Result<u64> {
        let mut meta = transaction.open_table(META)?;
        let id = meta.get(NEXT_ID)?.map_or(1, |id| id.value());
        meta.insert(NEXT_ID, id + 1)?;
        Ok(id)
    }

    fn create_store(
        &self,
        name: &str,
        key_path: Option<KeyPath>,
        auto_increment: bool,
    ) -> Result<CreateObjectResult> {
        let transaction = self.begin_write()?;
        {
            let mut stores = transaction.open_table(STORES)?;
            if stores.get(name)?.is_some() {
                return Ok(CreateObjectResult::AlreadyExists);
            }
            // https://w3c.github.io/IndexedDB/#key-generator-construct
            // The initial value of a key generator's current number is 1.
            let meta = StoreMeta {
                id: Self::next_id(&transaction)?,
                key_path,
                key_generator: auto_increment.then_some(1),
            };
            stores.insert(name, encode(&meta).as_slice())?;
        }
        transaction.commit()?;
        Ok(CreateObjectResult::Created)
    }

    fn delete_store(&self, name: &str) -> Result<()> {
        let transaction = self.begin_write()?;
        {
            let mut stores = transaction.open_table(STORES)?;
            let meta: StoreMeta = {
                let meta = stores.get(name)?.ok_or(RedbEngineError::StoreNotFound)?;
                decode(meta.value())?
            };
            stores.remove(name)?;
            let mut indexes = transaction.open_table(INDEXES)?;
            let mut index_ids = Vec::new();
            for entry in indexes.range((meta.id, "")..(meta.id + 1, ""))? {
                let (_, index) = entry?;
                index_ids.push(decode::<IndexMeta>(index.value())?.id);
            }
            indexes.retain_in((meta.id, "")..(meta.id + 1, ""), |_, _| false)?;
            let mut entries = transaction.open_table(INDEX_ENTRIES)?;
            for id in index_ids {
                let (start, end) = (id.to_be_bytes(), (id + 1).to_be_bytes());
                entries.retain_in(&start[..]..&end[..], |_, _| false)?;
            }
            let mut records = transaction.open_table(RECORDS)?;
            let (start, end) = (meta.id.to_be_bytes(), (meta.id + 1).to_be_bytes());
            records.retain_in(&start[..]..&end[..], |_, _| false)?;
            self.backfills
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retain(|_, backfill| backfill.store != meta.id);
        }
        transaction.commit()?;
        Ok(())
    }

    fn rename_store(&self, name: &str, new_name: &str) -> Result<()> {
        let transaction = self.begin_write()?;
        {
            let mut stores = transaction.open_table(STORES)?;
            let meta = {
                let Some(meta) = stores.remove(name)? else {
                    return Err(RedbEngineError::StoreNotFound);
                };
                meta.value().to_vec()
            };
            if stores.insert(new_name, meta.as_slice())?.is_some() {
                return Err(RedbEngineError::StoreExists);
            }
        }
        transaction.commit()?;
        Ok(())
    }

    fn finish_upgrade(&self, committed: bool) -> Result<()> {
        let savepoint = self
            .upgrade
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.upgrading.store(false, Ordering::SeqCst);
        self.backfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let Some(savepoint) = savepoint else {
            return Ok(());
        };
        let mut transaction = self.begin_write()?;
        if !committed {
            transaction.restore_savepoint(&savepoint)?;
        }
        // Make what the upgrade wrote, or the restored state, durable.
        transaction.commit()?;
        Ok(())
    }

    fn create_index(
        &self,
        store: &str,
        name: &str,
        key_path: KeyPath,
        unique: bool,
        multi_entry: bool,
    ) -> Result<CreateObjectResult> {
        let transaction = self.begin_write()?;
        let (store, index) = {
            let store = store_meta(&transaction, store)?;
            let mut indexes = transaction.open_table(INDEXES)?;
            if indexes.get((store.id, name))?.is_some() {
                return Ok(CreateObjectResult::AlreadyExists);
            }
            let meta = IndexMeta {
                id: Self::next_id(&transaction)?,
                key_path,
                unique,
                multi_entry,
            };
            indexes.insert((store.id, name), encode(&meta).as_slice())?;
            (store.id, meta.id)
        };
        transaction.commit()?;

        // The records the store has already are to be filled in by script.
        if self.upgrading.load(Ordering::SeqCst) {
            let mut records = BTreeSet::new();
            self.view(None)?
                .records(store, &IndexedDBKeyRange::default(), |key, _| {
                    records.insert(key.to_vec());
                    ControlFlow::Continue(())
                })?;
            if !records.is_empty() {
                self.backfills
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(index, Backfill { store, records });
            }
        }
        Ok(CreateObjectResult::Created)
    }

    /// The record under `primary_key` in store `store` was written or removed,
    /// so the indexes being filled in need not fill it in.
    fn forget_backfill(&self, store: u64, primary_key: &[u8]) {
        let mut backfills = self
            .backfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for backfill in backfills.values_mut() {
            if backfill.store == store {
                backfill.records.remove(primary_key);
            }
        }
    }

    /// The records that index `index_name` of store `store_name` has to be
    /// filled in for.
    fn index_backfill(&self, store_name: &str, index_name: &str) -> Result<IndexBackfill> {
        let view = self.view(None)?;
        let store = view.store(store_name)?;
        let index = view
            .index(store.id, index_name)?
            .ok_or(RedbEngineError::IndexNotFound)?;
        let primary_keys = self
            .backfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&index.id)
            .map(|backfill| backfill.records.clone())
            .unwrap_or_default();
        let mut records = Vec::with_capacity(primary_keys.len());
        for primary_key in primary_keys {
            if let Some(record) = view.record(store.id, &primary_key)? {
                let key = encoding::deserialize(&primary_key).ok_or(RedbEngineError::Corrupt)?;
                records.push((key, record.value));
            }
        }
        Ok(IndexBackfill {
            index: index.id,
            records,
        })
    }

    /// <https://w3c.github.io/IndexedDB/#dom-idbobjectstore-createindex>
    ///
    /// Add the keys script found for records to index `index`, which is being
    /// filled in. Records written since are left as they are. A unique index
    /// that would hold a key for two records is not changed.
    fn populate_index(
        &self,
        index: u64,
        records: Vec<RecordIndexKeys>,
    ) -> Result<PopulateIndexResult> {
        let mut backfills = self
            .backfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(backfill) = backfills.remove(&index) else {
            return Ok(PopulateIndexResult::Populated);
        };
        let transaction = self.begin_write()?;
        let populated = Self::add_index_keys(&transaction, index, &backfill, records)?;
        match populated {
            PopulateIndexResult::Populated => transaction.commit()?,
            PopulateIndexResult::ConstraintViolated => transaction.abort()?,
        }
        Ok(populated)
    }

    fn add_index_keys(
        transaction: &WriteTransaction,
        index: u64,
        backfill: &Backfill,
        records: Vec<RecordIndexKeys>,
    ) -> Result<PopulateIndexResult> {
        let unique = {
            let indexes = transaction.open_table(INDEXES)?;
            let mut unique = None;
            for entry in indexes.range((backfill.store, "")..(backfill.store + 1, ""))? {
                let (_, meta) = entry?;
                let meta: IndexMeta = decode(meta.value())?;
                if meta.id == index {
                    unique = Some(meta.unique);
                    break;
                }
            }
            match unique {
                Some(unique) => unique,
                // The index was deleted since.
                None => return Ok(PopulateIndexResult::Populated),
            }
        };
        let mut stored_records = transaction.open_table(RECORDS)?;
        let mut entries = transaction.open_table(INDEX_ENTRIES)?;
        for record in records {
            let primary_key = encoding::serialize(&record.primary_key);
            if !backfill.records.contains(&primary_key) {
                continue;
            }
            let key = record_key(backfill.store, &primary_key);
            let mut stored: StoredRecord = match stored_records.get(key.as_slice())? {
                Some(stored) => decode(stored.value())?,
                None => continue,
            };
            let mut seen = Vec::new();
            for index_key in &record.keys {
                let index_key = encoding::serialize(index_key);
                if seen.contains(&index_key) {
                    continue;
                }
                if unique && index_holder(&entries, index, &index_key, &primary_key)? {
                    return Ok(PopulateIndexResult::ConstraintViolated);
                }
                let entry = index_entry_key(index, &index_key, &primary_key);
                entries.insert(entry.as_slice(), primary_key.as_slice())?;
                stored.index_entries.push(entry);
                seen.push(index_key);
            }
            stored_records.insert(key.as_slice(), encode(&stored).as_slice())?;
        }
        Ok(PopulateIndexResult::Populated)
    }

    fn delete_index(&self, store: &str, name: &str) -> Result<()> {
        let transaction = self.begin_write()?;
        {
            let store = store_meta(&transaction, store)?;
            let mut indexes = transaction.open_table(INDEXES)?;
            let meta: IndexMeta = {
                let Some(meta) = indexes.remove((store.id, name))? else {
                    return Ok(());
                };
                decode(meta.value())?
            };
            let mut entries = transaction.open_table(INDEX_ENTRIES)?;
            let (start, end) = (meta.id.to_be_bytes(), (meta.id + 1).to_be_bytes());
            entries.retain_in(&start[..]..&end[..], |_, _| false)?;
            self.backfills
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&meta.id);
        }
        transaction.commit()?;
        Ok(())
    }

    fn rename_index(&self, store: &str, name: &str, new_name: &str) -> Result<()> {
        let transaction = self.begin_write()?;
        {
            let store = store_meta(&transaction, store)?;
            let mut indexes = transaction.open_table(INDEXES)?;
            let meta = {
                let Some(meta) = indexes.remove((store.id, name))? else {
                    return Err(RedbEngineError::IndexNotFound);
                };
                meta.value().to_vec()
            };
            indexes.insert((store.id, new_name), meta.as_slice())?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn set_version(&self, version: u64) -> Result<()> {
        let transaction = self.begin_write()?;
        transaction.open_table(META)?.insert(VERSION, version)?;
        transaction.commit()?;
        Ok(())
    }
}

fn store_meta(transaction: &WriteTransaction, name: &str) -> Result<StoreMeta> {
    let stores = transaction.open_table(STORES)?;
    let meta = stores.get(name)?.ok_or(RedbEngineError::StoreNotFound)?;
    decode(meta.value())
}

/// Whether index `index` has `index_key` for a record other than the one under
/// `primary_key`, in `entries` as a write transaction sees them.
fn index_holder(
    entries: &Table<&[u8], &[u8]>,
    index: u64,
    index_key: &[u8],
    primary_key: &[u8],
) -> Result<bool> {
    let prefix = index_entry_key(index, index_key, &[]);
    for entry in entries.range(prefix.as_slice()..)? {
        let (entry, _) = entry?;
        let Some(holder) = entry.value().strip_prefix(prefix.as_slice()) else {
            return Ok(false);
        };
        if holder != primary_key {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the database has its tables and its version.
fn is_set_up(database: &Database) -> Result<bool> {
    let read = database.begin_read()?;
    let tables: Vec<String> = read
        .list_tables()?
        .map(|table| table.name().to_owned())
        .collect();
    let names = [
        META.name(),
        STORES.name(),
        INDEXES.name(),
        RECORDS.name(),
        INDEX_ENTRIES.name(),
    ];
    if !names
        .iter()
        .all(|name| tables.iter().any(|table| table == name))
    {
        return Ok(false);
    }
    Ok(read.open_table(META)?.get(VERSION)?.is_some())
}

/// Open the database file at `path`. Returns also whether it was created, and
/// what makes its storage refuse every write.
fn open_store(path: &Path, key: &[u8; 32]) -> Result<(Database, bool, Arc<AtomicBool>)> {
    let (backend, created) = EncryptedBackend::open(path, key).map_err(|error| {
        if error.kind() == io::ErrorKind::WouldBlock {
            RedbEngineError::Database(redb::Error::DatabaseAlreadyOpen)
        } else {
            RedbEngineError::Io(error)
        }
    })?;
    let refuse_writes = backend.refuse_writes();
    let database = Database::builder()
        .set_cache_size(CACHE_SIZE)
        .create_with_backend(backend)?;
    // A database that is set up is not written to merely by being opened.
    if is_set_up(&database)? {
        return Ok((database, created, refuse_writes));
    }
    let mut transaction = database.begin_write()?;
    transaction.set_two_phase_commit(true);
    transaction.set_quick_repair(true);
    {
        let mut meta = transaction.open_table(META)?;
        if meta.get(VERSION)?.is_none() {
            // https://w3c.github.io/IndexedDB/#database-version
            // When a database is first created, its version is 0 (zero).
            meta.insert(VERSION, 0)?;
        }
        transaction.open_table(STORES)?;
        transaction.open_table(INDEXES)?;
        transaction.open_table(RECORDS)?;
        transaction.open_table(INDEX_ENTRIES)?;
    }
    transaction.commit()?;
    Ok((database, created, refuse_writes))
}

pub struct RedbEngine {
    shared: Arc<Shared>,
    read_pool: Arc<ThreadPool>,
    write_pool: Arc<ThreadPool>,
    created_db_path: bool,
}

impl RedbEngine {
    /// Open the database in `path`, or create it, with its key under
    /// `keyring`.
    ///
    /// `created` says whether the directory was just made for it, and
    /// `temporary` whether it is in client storage that is removed when the
    /// browser exits. A database that can't be read, because it is damaged or
    /// its key is gone, is set aside, and starts over empty. Without a
    /// credential store there is no database, except in temporary storage.
    pub fn new(
        keyring: Option<Arc<CredentialStore>>,
        path: PathBuf,
        created: bool,
        temporary: bool,
        pool: Arc<ThreadPool>,
    ) -> Result<Self> {
        std::fs::create_dir_all(&path).map_err(RedbEngineError::Io)?;
        let key =
            key::database_key(keyring.as_ref(), &path, temporary).map_err(RedbEngineError::Key)?;
        let file = path.join(STORE_FILE);
        // The key opened, so a file that can't be read with it is damaged, or
        // was encrypted with a key that was set aside. It is set aside in turn.
        let (database, created_file, refuse_writes) = match open_store(&file, &key) {
            Err(error) if error.is_permanent() => {
                warn!(
                    "Setting aside the IndexedDB database in {path:?}, and starting over: {error}"
                );
                set_aside(&file);
                if file.exists() {
                    return Err(error);
                }
                open_store(&file, &key)?
            },
            result => result?,
        };
        Ok(Self {
            shared: Arc::new(Shared {
                database,
                pending: Default::default(),
                upgrade: Mutex::new(None),
                upgrading: AtomicBool::new(false),
                backfills: Default::default(),
                refuse_writes,
            }),
            read_pool: pool.clone(),
            write_pool: pool,
            created_db_path: created || created_file,
        })
    }

    /// Returns whether the database was created by `new`.
    pub(crate) fn created_db_path(&self) -> bool {
        self.created_db_path
    }
}

/// The answer to a put that script has to repeat
/// ([`PutItemResult::KeyGeneratorMoved`]), and where it goes.
type RepeatPut = (GenericCallback<BackendResult<PutItemResult>>, PutItemResult);

/// Run `requests` in order. If one is a put that script has to repeat, the ones
/// after it are not run, and are returned with the answer to it.
fn run_requests(
    mut requests: VecDeque<KvsOperation>,
    mut run: impl FnMut(KvsOperation) -> Option<RepeatPut>,
) -> Option<(VecDeque<KvsOperation>, RepeatPut)> {
    while let Some(request) = requests.pop_front() {
        if let Some(repeat) = run(request) {
            return Some((requests, repeat));
        }
    }
    None
}

/// Run one request of a transaction. Reads see `pending`, and writes go to it.
fn run_request(
    shared: &Shared,
    store_name: &str,
    operation: AsyncOperation,
    pending: &mut Pending,
) -> Option<RepeatPut> {
    match operation {
        AsyncOperation::Schema(operation) => run_schema_request(shared, store_name, operation),
        AsyncOperation::ReadOnly(operation) => match shared.view(Some(pending)) {
            Ok(view) => run_read(&view, store_name, operation),
            Err(error) => AsyncOperation::ReadOnly(operation).notify_error(error.into()),
        },
        AsyncOperation::ReadWrite(operation) => {
            return run_write(shared, store_name, operation, pending);
        },
    }
    None
}

fn run_read(view: &View, store_name: &str, operation: AsyncReadOnlyOperation) {
    let store = match view.store(store_name) {
        Ok(store) => store,
        Err(error) => return AsyncOperation::ReadOnly(operation).notify_error(error.into()),
    };
    match operation {
        AsyncReadOnlyOperation::GetKey {
            callback,
            key_range,
        } => {
            let result = first_record(view, &store, &key_range).and_then(|record| {
                record
                    .map(|(key, _)| encoding::deserialize(&key).ok_or(RedbEngineError::Corrupt))
                    .transpose()
            });
            let _ = callback.send(result.map_err(Into::into));
        },
        AsyncReadOnlyOperation::GetItem {
            callback,
            key_range,
        } => {
            let result = first_record(view, &store, &key_range)
                .map(|record| record.map(|(_, record)| record.value));
            let _ = callback.send(result.map_err(Into::into));
        },
        AsyncReadOnlyOperation::GetAllKeys {
            callback,
            key_range,
            count,
        } => {
            let mut keys = Vec::new();
            let result = view
                .records(store.id, &key_range, |key, _| {
                    keys.push(encoding::deserialize(key));
                    limit_reached(keys.len(), count)
                })
                .and_then(|()| {
                    keys.into_iter()
                        .map(|key| key.ok_or(RedbEngineError::Corrupt))
                        .collect::<Result<Vec<_>>>()
                });
            let _ = callback.send(result.map_err(Into::into));
        },
        AsyncReadOnlyOperation::GetAllItems {
            callback,
            key_range,
            count,
        } => {
            let mut values = Vec::new();
            let result = view.records(store.id, &key_range, |_, record| {
                values.push(record.value);
                limit_reached(values.len(), count)
            });
            let _ = callback.send(result.map(|()| values).map_err(Into::into));
        },
        AsyncReadOnlyOperation::Count {
            callback,
            key_range,
        } => {
            let mut count = 0;
            let result = view.records(store.id, &key_range, |_, _| {
                count += 1;
                ControlFlow::Continue(())
            });
            let _ = callback.send(result.map(|()| count).map_err(Into::into));
        },
        AsyncReadOnlyOperation::Iterate {
            callback,
            key_range,
            index_name,
        } => {
            let result = match index_name {
                None => {
                    let mut records = Vec::new();
                    view.records(store.id, &key_range, |key, record| {
                        if let Some(key) = encoding::deserialize(key) {
                            records.push(IndexedDBRecord {
                                key: key.clone(),
                                primary_key: key,
                                value: record.value,
                            });
                        }
                        ControlFlow::Continue(())
                    })
                    .map(|()| records)
                },
                Some(index_name) => iterate_index(view, &store, &index_name, &key_range),
            };
            let _ = callback.send(result.map_err(Into::into));
        },
    }
}

fn limit_reached(found: usize, count: Option<u32>) -> ControlFlow<()> {
    match count {
        Some(count) if count > 0 && found >= count as usize => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    }
}

fn first_record(
    view: &View,
    store: &StoreMeta,
    range: &IndexedDBKeyRange,
) -> Result<Option<(Vec<u8>, StoredRecord)>> {
    let mut first = None;
    view.records(store.id, range, |key, record| {
        first = Some((key.to_vec(), record));
        ControlFlow::Break(())
    })?;
    Ok(first)
}

/// The records of index `index_name` whose index key is in `range`, ordered by
/// index key, then by primary key.
fn iterate_index(
    view: &View,
    store: &StoreMeta,
    index_name: &str,
    range: &IndexedDBKeyRange,
) -> Result<Vec<IndexedDBRecord>> {
    let index = view
        .index(store.id, index_name)?
        .ok_or(RedbEngineError::IndexNotFound)?;
    let mut records = Vec::new();
    view.index_entries(index.id, range, |index_key, primary_key| {
        let record = view
            .record(store.id, primary_key)?
            .ok_or(RedbEngineError::Corrupt)?;
        records.push(IndexedDBRecord {
            key: encoding::deserialize(&index_key).ok_or(RedbEngineError::Corrupt)?,
            primary_key: encoding::deserialize(primary_key).ok_or(RedbEngineError::Corrupt)?,
            value: record.value,
        });
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(records)
}

fn run_write(
    shared: &Shared,
    store_name: &str,
    operation: AsyncReadWriteOperation,
    pending: &mut Pending,
) -> Option<RepeatPut> {
    let store = match shared.view(None).and_then(|view| view.store(store_name)) {
        Ok(store) => store,
        Err(error) => {
            AsyncOperation::ReadWrite(operation).notify_error(error.into());
            return None;
        },
    };
    match operation {
        AsyncReadWriteOperation::PutItem {
            callback,
            key,
            value,
            should_overwrite,
            key_is_generated,
            retry: _,
            index_keys,
        } => {
            let result = put(
                shared,
                store_name,
                &store,
                PutRequest {
                    key,
                    value,
                    should_overwrite,
                    key_is_generated,
                    index_keys,
                },
                pending,
            );
            if let Ok(moved @ PutItemResult::KeyGeneratorMoved { .. }) = result {
                return Some((callback, moved));
            }
            let _ = callback.send(result.map_err(Into::into));
        },
        AsyncReadWriteOperation::RemoveItem {
            callback,
            key_range,
        } => {
            let result = remove(shared, &store, &key_range, pending);
            let _ = callback.send(result.map_err(Into::into));
        },
        AsyncReadWriteOperation::Clear(callback) => {
            let result = remove(shared, &store, &IndexedDBKeyRange::default(), pending);
            let _ = callback.send(result.map_err(Into::into));
        },
    }
    None
}

struct PutRequest {
    key: Option<IndexedDBKeyType>,
    value: Vec<u8>,
    should_overwrite: bool,
    key_is_generated: bool,
    index_keys: Vec<IndexKeys>,
}

/// <https://w3c.github.io/IndexedDB/#possibly-update-the-key-generator>
///
/// The current number that a generator at `current` gets when a record is stored
/// under `key`, if it moves.
fn possibly_update_key_generator(current: i64, key: &IndexedDBKeyType) -> Option<i64> {
    // Step 1. If the type of key is not number, abort these steps.
    let IndexedDBKeyType::Number(value) = key else {
        return None;
    };
    // Step 3. Set value to the minimum of value and 2^53.
    // Step 4. Set value to the largest integer not greater than value.
    let value = value.min(LAST_GENERATED_KEY as f64).floor();
    // Step 6. If value is greater than or equal to generator's current number,
    // then set generator's current number to value + 1.
    (value >= current as f64).then(|| value as i64 + 1)
}

/// <https://w3c.github.io/IndexedDB/#store-a-record-into-an-object-store>
fn put(
    shared: &Shared,
    store_name: &str,
    store: &StoreMeta,
    request: PutRequest,
    pending: &mut Pending,
) -> Result<PutItemResult> {
    // The key generator as this transaction left it.
    let key_generator = store.key_generator.map(|committed| {
        pending
            .key_generators
            .get(store_name)
            .copied()
            .unwrap_or(committed)
    });
    let (key, next_number) = match request.key {
        Some(key) if !request.key_is_generated => {
            // Step 2. Otherwise, if store uses a key generator, then possibly
            // update the key generator for store with key.
            let next =
                key_generator.and_then(|current| possibly_update_key_generator(current, &key));
            (key, next)
        },
        generated => {
            // Step 1. If store uses a key generator and key is undefined, then:
            // let key be the result of generating a key for store.
            let Some(current) = key_generator else {
                return Err(RedbEngineError::Io(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "missing key for a store without a key generator",
                )));
            };
            // If key is failure, then this operation failed with a
            // "ConstraintError" DOMException.
            if current > LAST_GENERATED_KEY {
                return Ok(PutItemResult::CannotOverwrite);
            }
            let key = IndexedDBKeyType::Number(current as f64);
            // Script generated the key for the value from the number it knew.
            if generated.is_some_and(|generated| generated != key) {
                return Ok(PutItemResult::KeyGeneratorMoved {
                    current_number: current,
                    value: request.value,
                    should_overwrite: request.should_overwrite,
                });
            }
            (key, Some(current + 1))
        },
    };
    let primary_key = encoding::serialize(&key);
    let view = shared.view(Some(pending))?;
    let existing = view.record(store.id, &primary_key)?;

    // Step 3. If the no-overwrite flag was given and a record already exists
    // in store with key, then return a "ConstraintError" DOMException.
    if existing.is_some() && !request.should_overwrite {
        return Ok(PutItemResult::CannotOverwrite);
    }

    // Step 5.1. For each index which references store: let index key be the
    // result of extracting a key from value with the index's key path (done
    // by script), and add the entries the index's flags call for. A unique
    // index that already has the key for another record fails the operation.
    let mut entries = Vec::new();
    for index_keys in request.index_keys {
        let Some(index) = view.index(store.id, &index_keys.index_name)? else {
            continue;
        };
        let mut seen = Vec::new();
        for index_key in &index_keys.keys {
            let index_key = encoding::serialize(index_key);
            if seen.contains(&index_key) {
                continue;
            }
            if index.unique &&
                view.index_holder(index.id, &index_key, &primary_key)?
                    .is_some()
            {
                return Ok(PutItemResult::CannotOverwrite);
            }
            entries.push(index_entry_key(index.id, &index_key, &primary_key));
            seen.push(index_key);
        }
    }
    drop(view);

    if let Some(next_number) = next_number {
        pending
            .key_generators
            .insert(store_name.to_owned(), next_number);
    }
    shared.forget_backfill(store.id, &primary_key);

    // Step 4. If a record already exists in store with key, then remove the
    // record from store using delete records from an object store.
    if let Some(existing) = existing {
        for entry in existing.index_entries {
            pending.index_entries.insert(entry, None);
        }
    }
    for entry in &entries {
        pending
            .index_entries
            .insert(entry.clone(), Some(primary_key.clone()));
    }
    // Step 5. Store a record in store containing key as its key and value as
    // its value.
    let record = StoredRecord {
        value: request.value,
        index_entries: entries,
    };
    pending
        .records
        .insert(record_key(store.id, &primary_key), Some(encode(&record)));
    Ok(PutItemResult::Key(key))
}

/// <https://w3c.github.io/IndexedDB/#delete-records-from-an-object-store>
fn remove(
    shared: &Shared,
    store: &StoreMeta,
    range: &IndexedDBKeyRange,
    pending: &mut Pending,
) -> Result<()> {
    let mut removed = Vec::new();
    shared
        .view(Some(pending))?
        .records(store.id, range, |key, record| {
            removed.push((key.to_vec(), record));
            ControlFlow::Continue(())
        })?;
    for (key, record) in removed {
        // Step 2. Remove all records, if any, from indexes referencing store
        // that reference the records removed.
        for entry in record.index_entries {
            pending.index_entries.insert(entry, None);
        }
        // Step 1. Remove all records, if any, from store's list of records
        // with key in range.
        pending.records.insert(record_key(store.id, &key), None);
        shared.forget_backfill(store.id, &key);
    }
    Ok(())
}

fn run_schema_request(shared: &Shared, store_name: &str, operation: AsyncSchemaOperation) {
    let (callback, result) = match operation {
        AsyncSchemaOperation::CreateObjectStore {
            callback,
            key_path,
            auto_increment,
        } => (
            callback,
            shared
                .create_store(store_name, key_path, auto_increment)
                .map(|_| ()),
        ),
        AsyncSchemaOperation::RenameObjectStore { callback, new_name } => {
            (callback, shared.rename_store(store_name, &new_name))
        },
        AsyncSchemaOperation::DeleteObjectStore { callback } => {
            (callback, shared.delete_store(store_name))
        },
        AsyncSchemaOperation::CreateIndex {
            callback,
            index_name,
            key_path,
            unique,
            multi_entry,
        } => (
            callback,
            shared
                .create_index(store_name, &index_name, key_path, unique, multi_entry)
                .map(|_| ()),
        ),
        AsyncSchemaOperation::DeleteIndex {
            callback,
            index_name,
        } => (callback, shared.delete_index(store_name, &index_name)),
        AsyncSchemaOperation::RenameIndex {
            callback,
            index_name,
            new_name,
        } => (
            callback,
            shared.rename_index(store_name, &index_name, &new_name),
        ),
        AsyncSchemaOperation::IndexBackfill {
            callback,
            index_name,
        } => {
            let result = shared.index_backfill(store_name, &index_name);
            let _ = callback.send(result.map_err(Into::into));
            return;
        },
        AsyncSchemaOperation::PopulateIndex {
            callback,
            index,
            records,
        } => {
            let result = shared.populate_index(index, records);
            let _ = callback.send(result.map_err(Into::into));
            return;
        },
    };
    if let Err(error) = result {
        let _ = callback.send(error.into());
    }
}

impl KvsEngine for RedbEngine {
    type Error = RedbEngineError;

    fn create_store(
        &self,
        store_name: &str,
        key_path: Option<KeyPath>,
        auto_increment: bool,
    ) -> Result<CreateObjectResult> {
        self.shared
            .create_store(store_name, key_path, auto_increment)
    }

    fn delete_store(&self, store_name: &str) -> Result<()> {
        self.shared.delete_store(store_name)
    }

    fn rename_store(&self, store_name: &str, new_name: &str) -> Result<()> {
        self.shared.rename_store(store_name, new_name)
    }

    fn close_store(&self, _store_name: &str) -> Result<()> {
        Ok(())
    }

    fn process_transaction(
        &self,
        serial_number: u64,
        transaction: KvsTransaction,
        on_complete: Box<dyn FnOnce(Option<VecDeque<KvsOperation>>) + Send + 'static>,
    ) {
        let pool = if transaction.mode == IndexedDBTxnMode::Readonly {
            &self.read_pool
        } else {
            &self.write_pool
        };
        let shared = self.shared.clone();
        pool.spawn(move || {
            let stopped = match transaction.mode {
                IndexedDBTxnMode::Readonly => {
                    let mut nothing = Pending::default();
                    run_requests(transaction.requests, |request| {
                        run_request(
                            &shared,
                            &request.store_name,
                            request.operation,
                            &mut nothing,
                        )
                    })
                },
                IndexedDBTxnMode::Readwrite => {
                    // Keep this transaction's writes aside until it commits.
                    let mut pending = shared
                        .pending
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&serial_number)
                        .unwrap_or_default();
                    let stopped = run_requests(transaction.requests, |request| {
                        run_request(
                            &shared,
                            &request.store_name,
                            request.operation,
                            &mut pending,
                        )
                    });
                    shared
                        .pending
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(serial_number, pending);
                    stopped
                },
                IndexedDBTxnMode::Versionchange => {
                    // The upgrade's savepoint undoes these writes if it aborts.
                    run_requests(transaction.requests, |request| {
                        let mut pending = Pending::default();
                        let repeat = run_request(
                            &shared,
                            &request.store_name,
                            request.operation,
                            &mut pending,
                        );
                        if let Err(error) = shared.apply(pending) {
                            warn!("Could not write an IndexedDB upgrade's change: {error}");
                        }
                        repeat
                    })
                },
            };
            // Nothing may use the database any more once the batch is done.
            drop(shared);
            match stopped {
                Some((requests, (callback, moved))) => {
                    on_complete(Some(requests));
                    let _ = callback.send(Ok(moved));
                },
                None => on_complete(None),
            }
        });
    }

    fn commit_transaction(&self, serial_number: u64) -> Result<()> {
        let pending = self
            .shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&serial_number);
        match pending {
            Some(pending) => self.shared.apply(pending),
            None => Ok(()),
        }
    }

    fn abort_transaction(&self, serial_number: u64) {
        self.shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&serial_number);
    }

    fn begin_upgrade(&self) -> Result<()> {
        self.shared
            .backfills
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let transaction = self.shared.begin_write()?;
        let savepoint = transaction.ephemeral_savepoint()?;
        transaction.commit()?;
        *self
            .shared
            .upgrade
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(savepoint);
        self.shared.upgrading.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn finish_upgrade(&self, committed: bool) -> Result<()> {
        let result = self.shared.finish_upgrade(committed);
        if result.is_err() {
            // What the upgrade wrote must not be kept when this is closed.
            self.shared.refuse_writes.store(true, Ordering::SeqCst);
        }
        result
    }

    fn key_generator_current_number(&self, store_name: &str) -> Option<i64> {
        self.shared
            .view(None)
            .and_then(|view| view.store(store_name))
            .ok()
            .and_then(|store| store.key_generator)
    }

    fn set_key_generator_current_number(
        &self,
        store_name: &str,
        current_number: i64,
    ) -> Result<()> {
        self.shared.update_store(store_name, |meta| {
            if meta.key_generator.is_some() {
                meta.key_generator = Some(current_number);
            }
        })
    }

    fn key_path(&self, store_name: &str) -> Option<KeyPath> {
        self.shared
            .view(None)
            .and_then(|view| view.store(store_name))
            .ok()
            .and_then(|store| store.key_path)
    }

    fn object_store_names(&self) -> Result<Vec<String>> {
        let read = self.shared.database.begin_read()?;
        let stores = read.open_table(STORES)?;
        stores
            .iter()?
            .map(|entry| Ok(entry?.0.value().to_owned()))
            .collect()
    }

    fn object_store_ids(&self) -> Result<Vec<(i64, String)>> {
        let read = self.shared.database.begin_read()?;
        let stores = read.open_table(STORES)?;
        stores
            .iter()?
            .map(|entry| {
                let (name, meta) = entry?;
                let meta: StoreMeta = decode(meta.value())?;
                Ok((meta.id as i64, name.value().to_owned()))
            })
            .collect()
    }

    fn indexes(&self, store_name: &str) -> Result<Vec<IndexedDBIndex>> {
        let view = self.shared.view(None)?;
        let store = view.store(store_name)?;
        let indexes = view.read.open_table(INDEXES)?;
        indexes
            .range((store.id, "")..(store.id + 1, ""))?
            .map(|entry| {
                let (key, meta) = entry?;
                let meta: IndexMeta = decode(meta.value())?;
                Ok(IndexedDBIndex {
                    name: key.value().1.to_owned(),
                    key_path: meta.key_path,
                    multi_entry: meta.multi_entry,
                    unique: meta.unique,
                })
            })
            .collect()
    }

    fn create_index(
        &self,
        store_name: &str,
        index_name: String,
        key_path: KeyPath,
        unique: bool,
        multi_entry: bool,
    ) -> Result<CreateObjectResult> {
        self.shared
            .create_index(store_name, &index_name, key_path, unique, multi_entry)
    }

    fn delete_index(&self, store_name: &str, index_name: String) -> Result<()> {
        self.shared.delete_index(store_name, &index_name)
    }

    fn version(&self) -> Result<u64> {
        let read = self.shared.database.begin_read()?;
        let meta = read.open_table(META)?;
        Ok(meta.get(VERSION)?.map_or(0, |version| version.value()))
    }

    fn set_version(&self, version: u64) -> Result<()> {
        self.shared.set_version(version)
    }
}

impl MallocSizeOf for RedbEngine {
    fn size_of(&self, _ops: &mut MallocSizeOfOps) -> usize {
        let pending: usize = self
            .shared
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .map(Pending::size)
            .sum();
        CACHE_SIZE + pending
    }
}

#[cfg(test)]
mod tests;
