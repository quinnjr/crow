/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod engines;

use std::borrow::ToOwned;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::thread;

use log::{debug, error, trace, warn};
use rustc_hash::{FxHashMap, FxHashSet};
use satellite_macros::MallocSizeOf;
use uuid::Uuid;

use crate::base::generic_channel::{self, GenericReceiver, GenericSender, ReceiveError};
use crate::base::threadpool::ThreadPool;
use crate::malloc_size_of::MallocSizeOf;
use crate::profile_traits::generic_callback::GenericCallback;
use crate::profile_traits::mem::{
    ProcessReports, ProfilerChan as MemProfilerChan, Report, ReportKind, perform_memory_report,
};
use crate::profile_traits::path;
pub use crate::storage::indexeddb::engines::delete_key;
use crate::storage::indexeddb::engines::{KvsEngine, KvsOperation, KvsTransaction, RedbEngine};
use crate::storage::kv::OpenKeyring;
use crate::storage_traits::client_storage::StorageProxyMap;
use crate::storage_traits::indexeddb::{
    AsyncOperation, AsyncReadWriteOperation, BackendError, BackendResult, ConnectionMsg,
    CreateObjectResult, DatabaseInfo, DbResult, IndexedDBIndex, IndexedDBObjectStore,
    IndexedDBThreadMsg, IndexedDBTxnMode, KeyPath, SyncOperation, TxnCompleteMsg,
};
use crate::url::origin::ImmutableOrigin;

pub trait IndexedDBThreadFactory {
    fn new(
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
        open_keyring: OpenKeyring,
        temporary: bool,
    ) -> Self;
}

impl IndexedDBThreadFactory for GenericSender<IndexedDBThreadMsg> {
    fn new(
        mem_profiler_chan: MemProfilerChan,
        reporter_name: String,
        open_keyring: OpenKeyring,
        temporary: bool,
    ) -> GenericSender<IndexedDBThreadMsg> {
        let (chan, port) = generic_channel::channel().unwrap();
        let chan2 = chan.clone();

        let manager_sender = chan.clone();

        thread::Builder::new()
            .name("IndexedDBManager".to_owned())
            .spawn(move || {
                mem_profiler_chan.run_with_memory_reporting(
                    || IndexedDBManager::new(port, manager_sender, open_keyring, temporary).start(),
                    reporter_name,
                    chan2,
                    IndexedDBThreadMsg::CollectMemoryReport,
                );
            })
            .expect("Thread spawning failed");

        chan
    }
}

/// A key used to track databases.
#[derive(Clone, Debug, Eq, Hash, MallocSizeOf, PartialEq)]
pub struct IndexedDBDescription {
    pub origin: ImmutableOrigin,
    pub name: String,
}

/// What an upgrade goes back to when it aborts: the names of the object stores,
/// the version, and the object stores with their ids.
type BeforeUpgrade = (Vec<String>, u64, Vec<(i64, IndexedDBObjectStore)>);

#[derive(MallocSizeOf)]
struct TxnInfo {
    created_seq: u64,
    mode: IndexedDBTxnMode,
    scope: HashSet<String>,
    live: bool,
}

#[derive(MallocSizeOf)]
struct IndexedDBEnvironment<E: KvsEngine> {
    engine: E,
    manager_sender: GenericSender<IndexedDBThreadMsg>,
    transactions: FxHashMap<u64, KvsTransaction>,
    next_created_seq: u64,
    txn_info: FxHashMap<u64, TxnInfo>,
    queued_readwrite: VecDeque<u64>,
    queued_readonly: VecDeque<u64>,
    // Fast membership checks + de-dup for queued_*.
    queued_readwrite_set: FxHashSet<u64>,
    queued_readonly_set: FxHashSet<u64>,
    running_readwrite: Option<u64>,
    running_readonly: HashSet<u64>,
    handled_next_unhandled_request_id: FxHashMap<u64, u64>,
    handled_pending: FxHashMap<u64, HashSet<u64>>,
    pending_commit_callbacks: FxHashMap<u64, Vec<GenericCallback<TxnCompleteMsg>>>,
    pending_abort_callbacks: FxHashMap<u64, Vec<GenericCallback<TxnCompleteMsg>>>,
    /// The transactions that run nothing until script repeats a put whose key
    /// the store's key generator no longer gives
    /// ([`PutItemResult::KeyGeneratorMoved`]).
    ///
    /// [`PutItemResult::KeyGeneratorMoved`]: crate::storage_traits::indexeddb::PutItemResult::KeyGeneratorMoved
    awaiting_put: FxHashSet<u64>,
}

impl<E: KvsEngine> IndexedDBEnvironment<E> {
    fn new(
        engine: E,
        manager_sender: GenericSender<IndexedDBThreadMsg>,
    ) -> IndexedDBEnvironment<E> {
        IndexedDBEnvironment {
            engine,
            manager_sender,
            transactions: FxHashMap::default(),
            next_created_seq: 0,
            txn_info: FxHashMap::default(),
            queued_readwrite: VecDeque::new(),
            queued_readonly: VecDeque::new(),
            queued_readwrite_set: FxHashSet::default(),
            queued_readonly_set: FxHashSet::default(),
            running_readwrite: None,
            running_readonly: HashSet::new(),
            handled_next_unhandled_request_id: FxHashMap::default(),
            handled_pending: FxHashMap::default(),
            pending_commit_callbacks: FxHashMap::default(),
            pending_abort_callbacks: FxHashMap::default(),
            awaiting_put: FxHashSet::default(),
        }
    }

    fn register_transaction(&mut self, txn: u64, mode: IndexedDBTxnMode, scope: Vec<String>) {
        if self.txn_info.contains_key(&txn) {
            return;
        }
        let created_seq = self.next_created_seq;
        self.next_created_seq += 1;
        self.txn_info.insert(
            txn,
            TxnInfo {
                created_seq,
                mode: mode.clone(),
                scope: scope.into_iter().collect(),
                live: true,
            },
        );
        self.transactions
            .entry(txn)
            .or_insert_with(|| KvsTransaction {
                requests: VecDeque::new(),
                mode,
            });
    }

    fn scopes_overlap(a: &TxnInfo, b: &TxnInfo) -> bool {
        // From <https://w3c.github.io/IndexedDB/#upgrade-transaction-construct>
        // > An upgrade transaction is exclusive. The steps to open a database connection
        // > ensure that only one connection to the database is open when an upgrade
        // > transaction is live.
        //
        // This mean that versionupgrade transactions are always overlapping with others.
        // They are defined to contain all of the object stores in the database.
        if a.mode == IndexedDBTxnMode::Versionchange || b.mode == IndexedDBTxnMode::Versionchange {
            return true;
        }

        !a.scope.is_disjoint(&b.scope)
    }

    fn earlier_overlapping_live_exists<F>(&self, transaction: u64, predicate: F) -> bool
    where
        F: Fn(&TxnInfo) -> bool,
    {
        let Some(current) = self.txn_info.get(&transaction) else {
            return false;
        };

        let comes_before = |other_transaction: &TxnInfo| {
            other_transaction.live && other_transaction.created_seq < current.created_seq
        };

        self.txn_info.iter().any(|(other_transaction, other)| {
            *other_transaction != transaction &&
                comes_before(other) &&
                Self::scopes_overlap(current, other) &&
                predicate(other)
        })
    }

    fn can_start_by_spec(&self, txn: u64) -> bool {
        let Some(info) = self.txn_info.get(&txn) else {
            return false;
        };
        if self.awaiting_put.contains(&txn) {
            return false;
        }
        match info.mode {
            IndexedDBTxnMode::Readonly => !self.earlier_overlapping_live_exists(txn, |other| {
                other.mode != IndexedDBTxnMode::Readonly
            }),
            IndexedDBTxnMode::Readwrite | IndexedDBTxnMode::Versionchange => {
                !self.earlier_overlapping_live_exists(txn, |_other| true)
            },
        }
    }

    fn enqueue_txn(&mut self, txn: u64, mode: &IndexedDBTxnMode) {
        match mode {
            IndexedDBTxnMode::Readonly => {
                if self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
            },
            _ => {
                if self.queued_readwrite_set.insert(txn) {
                    self.queued_readwrite.push_back(txn);
                }
            },
        }
    }

    fn queue_operation(
        &mut self,
        store_name: &str,
        serial_number: u64,
        mode: IndexedDBTxnMode,
        operation: AsyncOperation,
    ) {
        // A repeated put takes the place of the one the transaction stopped at,
        // before the requests made after it.
        if matches!(
            operation,
            AsyncOperation::ReadWrite(AsyncReadWriteOperation::PutItem { retry: true, .. })
        ) {
            // The transaction may have been aborted since.
            if self.awaiting_put.remove(&serial_number) &&
                let Some(transaction) = self.transactions.get_mut(&serial_number)
            {
                transaction.requests.push_front(KvsOperation {
                    operation,
                    store_name: String::from(store_name),
                });
                self.enqueue_txn(serial_number, &mode);
            }
            return;
        }
        let mut enqueue_mode = None;
        match self.transactions.entry(serial_number) {
            Entry::Occupied(mut entry) => {
                let transaction = entry.get_mut();
                let transaction_mode = transaction.mode.clone();
                let was_empty = transaction.requests.is_empty();
                transaction.requests.push_back(KvsOperation {
                    operation,
                    store_name: String::from(store_name),
                });
                if was_empty {
                    // If the queue was empty and we just added work, we must enqueue the txn
                    // even if it is currently running a prior batch. The next batch will run
                    // after EngineTxnBatchComplete triggers scheduling again.
                    enqueue_mode = Some(transaction_mode);
                }
            },
            Entry::Vacant(entry) => {
                entry
                    .insert(KvsTransaction {
                        requests: VecDeque::new(),
                        mode: mode.clone(),
                    })
                    .requests
                    .push_back(KvsOperation {
                        operation,
                        store_name: String::from(store_name),
                    });
                enqueue_mode = Some(mode);
            },
        };
        if let Some(mode) = enqueue_mode {
            self.enqueue_txn(serial_number, &mode);
        }
    }

    /// The batch of `txn` stopped at a put that script has to repeat: keep
    /// `requests`, which were not run, until it does.
    fn await_put(&mut self, txn: u64, requests: Vec<(String, AsyncOperation)>) {
        let Some(transaction) = self.transactions.get_mut(&txn) else {
            // It was aborted.
            return;
        };
        for (store_name, operation) in requests.into_iter().rev() {
            transaction.requests.push_front(KvsOperation {
                store_name,
                operation,
            });
        }
        self.awaiting_put.insert(txn);
    }

    /// <https://w3c.github.io/IndexedDB/#transaction-scheduling>
    fn schedule_transactions(&mut self, origin: ImmutableOrigin, db_name: &str) {
        let readonly_len = self.queued_readonly.len();
        for _ in 0..readonly_len {
            let Some(txn) = self.queued_readonly.pop_front() else {
                break;
            };

            self.queued_readonly_set.remove(&txn);

            let Some(transaction) = self.transactions.get(&txn) else {
                continue;
            };
            if self.running_readonly.contains(&txn) {
                if !transaction.requests.is_empty() && self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
                continue;
            }
            if transaction.requests.is_empty() {
                continue;
            }
            if !self.can_start_by_spec(txn) {
                if self.queued_readonly_set.insert(txn) {
                    self.queued_readonly.push_back(txn);
                }
                continue;
            }

            // Mark running and start async.
            // DO NOT clear here; clear on EngineTxnBatchComplete.
            self.running_readonly.insert(txn);
            self.start_transaction(origin.clone(), db_name.to_string(), txn, None);
        }

        // Start at most one readwrite txn.
        if self.running_readwrite.is_some() {
            return;
        }
        let readwrite_len = self.queued_readwrite.len();
        for _ in 0..readwrite_len {
            let Some(txn) = self.queued_readwrite.pop_front() else {
                break;
            };

            self.queued_readwrite_set.remove(&txn);

            let Some(transaction) = self.transactions.get(&txn) else {
                continue;
            };

            if self.running_readwrite == Some(txn) {
                if !transaction.requests.is_empty() && self.queued_readwrite_set.insert(txn) {
                    self.queued_readwrite.push_back(txn);
                }
                continue;
            }

            if transaction.requests.is_empty() {
                continue;
            }
            if !self.can_start_by_spec(txn) {
                if self.queued_readwrite_set.insert(txn) {
                    self.queued_readwrite.push_back(txn);
                }
                continue;
            }

            // Mark running and start async.
            // DO NOT clear here; clear on EngineTxnBatchComplete.
            self.running_readwrite = Some(txn);
            self.start_transaction(origin, db_name.to_string(), txn, None);
            return;
        }
    }

    // Executes all requests for a transaction (without committing)
    fn start_transaction(
        &mut self,
        origin: ImmutableOrigin,
        db_name: String,
        txn: u64,
        sender: Option<GenericSender<BackendResult<()>>>,
    ) {
        // https://w3c.github.io/IndexedDB/#transaction-lifetime
        // Take the current queued batch of requests for this txn.
        // If more requests arrive while the engine is running, they’ll be queued into
        // transaction.requests and scheduled in a later batch once we receive EngineTxnBatchComplete.
        let (mode, requests) = match self.transactions.get_mut(&txn) {
            Some(transaction) => {
                let mode = transaction.mode.clone();
                let requests = std::mem::take(&mut transaction.requests);
                (mode, requests)
            },
            None => {
                // If a manual starter is waiting, treat as "nothing to do".
                if let Some(sender) = sender {
                    let _ = sender.send(Ok(()));
                }
                return;
            },
        };

        if requests.is_empty() {
            if let Some(sender) = sender {
                let _ = sender.send(Ok(()));
            }
            // Important: if there was no work, do NOT send EngineTxnBatchComplete,
            // otherwise we can create a pointless reschedule loop.
            return;
        }

        let manager_sender = self.manager_sender.clone();
        self.engine.process_transaction(
            txn,
            KvsTransaction { mode, requests },
            Box::new(move |stopped| {
                // Notify the manager thread when the engine finishes so it can:
                // - clear running_readonly / running_readwrite
                // - re-run scheduling (maybe start next queued txn or next batch)
                if let Err(err) = manager_sender.send(IndexedDBThreadMsg::EngineTxnBatchComplete {
                    origin,
                    db_name,
                    txn,
                    stopped: stopped.map(|requests| {
                        requests
                            .into_iter()
                            .map(|request| (request.store_name, request.operation))
                            .collect()
                    }),
                }) {
                    error!(
                        "Failed to send IndexedDBThreadMsg::EngineTxnBatchComplete: {:?}",
                        err
                    );
                    // TODO: Prevent backend/manager shutdown while a transaction batch is
                    // running so completion notification cannot be dropped in normal flow.
                }

                // We have a sender if the transaction is started manually, and they
                // probably want to know when it is finished.
                if let Some(sender) = sender {
                    let _ = sender.send(Ok(()));
                }
            }),
        );
    }

    fn mark_request_handled(&mut self, txn: u64, request_id: u64) {
        let current = self
            .handled_next_unhandled_request_id
            .get(&txn)
            .copied()
            .unwrap_or(0);
        if request_id == current {
            let mut next = current + 1;
            if let Some(pending) = self.handled_pending.get_mut(&txn) {
                while pending.remove(&next) {
                    next += 1;
                }
                if pending.is_empty() {
                    self.handled_pending.remove(&txn);
                }
            }
            self.handled_next_unhandled_request_id.insert(txn, next);
        } else if request_id > current {
            self.handled_pending
                .entry(txn)
                .or_default()
                .insert(request_id);
        }
    }

    fn is_running(&self, txn: u64) -> bool {
        self.running_readwrite == Some(txn) || self.running_readonly.contains(&txn)
    }

    fn can_notify_txn_maybe_commit(&self, txn: u64) -> bool {
        if self.is_running(txn) || self.awaiting_put.contains(&txn) {
            return false;
        }
        // Avoid if the txn is still queued or has queued operations.
        if self.queued_readonly_set.contains(&txn) || self.queued_readwrite_set.contains(&txn) {
            return false;
        }
        match self.transactions.get(&txn) {
            Some(t) => t.requests.is_empty(),
            None => true,
        }
    }

    fn can_commit_now(&self, txn: u64) -> bool {
        self.can_start_by_spec(txn) && self.can_notify_txn_maybe_commit(txn)
    }

    fn queue_pending_commit_callback(
        &mut self,
        txn: u64,
        callback: GenericCallback<TxnCompleteMsg>,
    ) {
        self.pending_commit_callbacks
            .entry(txn)
            .or_default()
            .push(callback);
    }

    fn take_pending_commit_callbacks(&mut self, txn: u64) -> Vec<GenericCallback<TxnCompleteMsg>> {
        self.pending_commit_callbacks
            .remove(&txn)
            .unwrap_or_default()
    }

    fn maybe_commit_candidates(&self) -> Vec<u64> {
        let mut candidates: Vec<(u64, u64)> = self
            .txn_info
            .iter()
            .filter_map(|(txn, info)| {
                if !info.live || !self.can_commit_now(*txn) {
                    return None;
                }
                Some((*txn, info.created_seq))
            })
            .collect();
        candidates.sort_by_key(|(_, created_seq)| *created_seq);
        candidates.into_iter().map(|(txn, _)| txn).collect()
    }

    fn finish_transaction(&mut self, txn: u64) {
        // A transaction that finished without committing changes nothing.
        self.engine.abort_transaction(txn);
        if let Some(info) = self.txn_info.get_mut(&txn) {
            info.live = false;
        }
        self.txn_info.remove(&txn);
        self.transactions.remove(&txn);
        self.queued_readonly.retain(|queued| *queued != txn);
        self.queued_readwrite.retain(|queued| *queued != txn);
        self.queued_readonly_set.remove(&txn);
        self.queued_readwrite_set.remove(&txn);
        if self.running_readwrite == Some(txn) {
            self.running_readwrite = None;
        }
        self.running_readonly.remove(&txn);
        self.handled_next_unhandled_request_id.remove(&txn);
        self.handled_pending.remove(&txn);
        self.pending_commit_callbacks.remove(&txn);
        self.awaiting_put.remove(&txn);
    }

    /// Drop the requests of `txn` that did not start, without answering them:
    /// its page is gone, or was told that it was aborted.
    fn drop_queued_requests(&mut self, txn: u64) {
        if let Some(transaction) = self.transactions.get_mut(&txn) {
            transaction.requests.clear();
        }
        self.awaiting_put.remove(&txn);
    }

    fn abort_transaction(&mut self, txn: u64) {
        // https://w3c.github.io/IndexedDB/#abort-a-transaction
        // Step 1. All the changes made to the database by the transaction are
        // reverted.
        //
        // https://w3c.github.io/IndexedDB/#key-generator-construct
        // Likewise, if a transaction is aborted, the current number of the key
        // generator for each object store in the transaction's scope is reverted.
        //
        // The engine keeps both aside until the transaction commits.
        self.engine.abort_transaction(txn);

        // Keep scheduling metadata until script reports TransactionFinished.
        // https://w3c.github.io/IndexedDB/#transaction-lifetime
        self.transactions.remove(&txn);
        self.queued_readonly.retain(|queued| *queued != txn);
        self.queued_readwrite.retain(|queued| *queued != txn);
        self.queued_readonly_set.remove(&txn);
        self.queued_readwrite_set.remove(&txn);
        if self.running_readwrite == Some(txn) {
            self.running_readwrite = None;
        }
        self.running_readonly.remove(&txn);
        self.handled_next_unhandled_request_id.remove(&txn);
        self.handled_pending.remove(&txn);
        self.pending_commit_callbacks.remove(&txn);
        self.awaiting_put.remove(&txn);
    }

    /// <https://w3c.github.io/IndexedDB/#commit-a-transaction>
    ///
    /// Write the transaction's changes to the database, all at once.
    fn commit(&self, txn: u64) -> BackendResult<()> {
        self.engine.commit_transaction(txn).map_err(|error| {
            error!("Failed to commit IndexedDB transaction {txn}: {error:?}");
            error.into()
        })
    }

    fn key_generator_current_number(&self, store_name: &str) -> Option<i64> {
        self.engine.key_generator_current_number(store_name)
    }

    fn set_key_generator_current_number(
        &self,
        store_name: &str,
        current_number: i64,
    ) -> DbResult<()> {
        self.engine
            .set_key_generator_current_number(store_name, current_number)
            .map_err(|err| format!("{err:?}"))
    }

    /// <https://w3c.github.io/IndexedDB/#key-generator-construct>
    fn object_store(&self, store_name: &str) -> DbResult<IndexedDBObjectStore> {
        // A key generator has a current number.
        let key_generator_current_number = self.key_generator_current_number(store_name);
        Ok(IndexedDBObjectStore {
            key_path: self.key_path(store_name),
            has_key_generator: key_generator_current_number.is_some(),
            key_generator_current_number,
            indexes: self.indexes(store_name)?,
            name: store_name.to_string(),
        })
    }

    fn object_stores(&self) -> DbResult<Vec<(i64, IndexedDBObjectStore)>> {
        self.object_store_ids()?
            .into_iter()
            .map(|(id, store_name)| Ok((id, self.object_store(&store_name)?)))
            .collect()
    }

    fn key_path(&self, store_name: &str) -> Option<KeyPath> {
        self.engine.key_path(store_name)
    }

    fn object_store_names(&self) -> DbResult<Vec<String>> {
        self.engine
            .object_store_names()
            .map_err(|err| format!("{err:?}"))
    }

    fn object_store_ids(&self) -> DbResult<Vec<(i64, String)>> {
        self.engine
            .object_store_ids()
            .map_err(|err| format!("{err:?}"))
    }

    fn indexes(&self, store_name: &str) -> DbResult<Vec<IndexedDBIndex>> {
        self.engine
            .indexes(store_name)
            .map_err(|err| format!("{err:?}"))
    }

    fn create_index(
        &self,
        store_name: &str,
        index_name: String,
        key_path: KeyPath,
        unique: bool,
        multi_entry: bool,
    ) -> DbResult<CreateObjectResult> {
        self.engine
            .create_index(store_name, index_name, key_path, unique, multi_entry)
            .map_err(|err| format!("{err:?}"))
    }

    fn delete_index(&self, store_name: &str, index_name: String) -> DbResult<()> {
        self.engine
            .delete_index(store_name, index_name)
            .map_err(|err| format!("{err:?}"))
    }

    fn create_object_store(
        &mut self,
        store_name: &str,
        key_path: Option<KeyPath>,
        auto_increment: bool,
    ) -> DbResult<CreateObjectResult> {
        self.engine
            .create_store(store_name, key_path, auto_increment)
            .map_err(|err| format!("{err:?}"))
    }

    fn rename_object_store(&mut self, store_name: &str, new_name: &str) -> DbResult<()> {
        self.engine
            .rename_store(store_name, new_name)
            .map_err(|err| format!("{err:?}"))
    }

    fn delete_object_store(&mut self, store_name: &str) -> DbResult<()> {
        // https://www.w3.org/TR/IndexedDB-3/#dom-idbdatabase-deleteobjectstore
        // Step 7. Destroy store.
        let indexes = self
            .engine
            .indexes(store_name)
            .map_err(|err| format!("{err:?}"))?;
        for index in indexes {
            self.engine
                .delete_index(store_name, index.name)
                .map_err(|err| format!("{err:?}"))?;
        }
        self.engine
            .delete_store(store_name)
            .map_err(|err| format!("{err:?}"))
    }

    /// Restores the object-store metadata snapshot captured before an aborted
    /// upgrade: remove stores/indexes created during the aborted upgrade, revert
    /// renamed stores, create stores/indexes that existed before it, and reset
    /// key-generator current numbers for stores that use key generators.
    fn restore_object_stores(
        &mut self,
        object_stores: &[(i64, IndexedDBObjectStore)],
    ) -> DbResult<()> {
        let expected_store_names: HashMap<i64, &str> = object_stores
            .iter()
            .map(|(id, store)| (*id, store.name.as_str()))
            .collect();

        let mut current_store_names = HashSet::new();
        let mut renamed_stores = Vec::new();
        for (id, store_name) in self.object_store_ids()? {
            match expected_store_names.get(&id) {
                None => self.delete_object_store(&store_name)?,
                Some(&expected_name) if expected_name != store_name => {
                    renamed_stores.push((store_name, expected_name))
                },
                Some(_) => {
                    current_store_names.insert(store_name);
                },
            }
        }

        // Move renamed stores to unused names first, so that stores whose names
        // were swapped during the upgrade don't collide while being restored.
        let mut taken_names: HashSet<String> = current_store_names
            .iter()
            .cloned()
            .chain(renamed_stores.iter().map(|(name, _)| name.clone()))
            .chain(expected_store_names.values().map(|name| name.to_string()))
            .collect();
        let mut moved_stores = Vec::with_capacity(renamed_stores.len());
        for (store_name, expected_name) in renamed_stores {
            let temporary_name = (0..)
                .map(|n| format!("{store_name}-{n}"))
                .find(|name| !taken_names.contains(name))
                .expect("There should always be an unused name");
            self.rename_object_store(&store_name, &temporary_name)?;
            taken_names.insert(temporary_name.clone());
            moved_stores.push((temporary_name, expected_name));
        }
        for (temporary_name, expected_name) in moved_stores {
            self.rename_object_store(&temporary_name, expected_name)?;
            current_store_names.insert(expected_name.to_string());
        }

        for (_, store) in object_stores {
            if !current_store_names.contains(&store.name) {
                // https://w3c.github.io/IndexedDB/#key-generator-construct
                // The initial value of a key generator’s current number is 1,
                // set when the associated object store is created.
                self.create_object_store(
                    &store.name,
                    store.key_path.clone(),
                    store.has_key_generator,
                )?;
                current_store_names.insert(store.name.clone());
            }

            if let Some(current_number) = store.key_generator_current_number {
                // https://w3c.github.io/IndexedDB/#key-generator-construct
                // Modifying a key generator’s current number is considered part
                // of a database operation. This means that if the operation
                // fails and the operation is reverted, the current number is
                // reverted to the value it had before the operation started.
                // Likewise, if a transaction is aborted, the current number of
                // the key generator for each object store in the transaction’s
                // scope is reverted to the value it had before the transaction
                // was started.
                self.set_key_generator_current_number(&store.name, current_number)?;
            }

            let mut current_index_names: HashSet<String> = self
                .indexes(&store.name)?
                .into_iter()
                .map(|index| index.name)
                .collect();
            let expected_index_names: HashSet<String> = store
                .indexes
                .iter()
                .map(|index| index.name.clone())
                .collect();

            for index_name in current_index_names.clone() {
                if !expected_index_names.contains(&index_name) {
                    self.delete_index(&store.name, index_name.clone())?;
                    current_index_names.remove(&index_name);
                }
            }

            for index in &store.indexes {
                if !current_index_names.contains(&index.name) {
                    self.create_index(
                        &store.name,
                        index.name.clone(),
                        index.key_path.clone(),
                        index.unique,
                        index.multi_entry,
                    )?;
                }
            }
        }

        Ok(())
    }

    fn version(&self) -> Result<u64, E::Error> {
        self.engine.version()
    }

    fn set_version(&mut self, version: u64) -> DbResult<()> {
        self.engine
            .set_version(version)
            .map_err(|err| format!("{err:?}"))
    }

    /// <https://w3c.github.io/IndexedDB/#abort-a-transaction>
    ///
    /// > When a transaction is aborted the implementation must undo (roll back) any changes that
    /// > were made to the database during that transaction.
    ///
    /// This only aborts the transaction if one was previously queued by adding an abort
    /// callback to [`Self::pending_abort_callbacks`].
    ///
    fn abort(&mut self, origin: &ImmutableOrigin, database_name: &str, transaction: u64) -> bool {
        let message = || TxnCompleteMsg {
            origin: origin.clone(),
            db_name: database_name.into(),
            txn: transaction,
            result: Err(BackendError::Abort),
        };

        let Some(abort_callbacks) = self.pending_abort_callbacks.remove(&transaction) else {
            return false;
        };
        if abort_callbacks.is_empty() {
            return false;
        }

        for callback in self
            .take_pending_commit_callbacks(transaction)
            .into_iter()
            .chain(abort_callbacks)
        {
            if callback.send(message()).is_err() {
                error!(
                    "Failed to send deferred abort completion for \
                    database '{database_name}' transaction {transaction}.",
                );
            }
        }

        self.abort_transaction(transaction);
        self.schedule_transactions(origin.clone(), database_name);
        true
    }
}

/// <https://w3c.github.io/IndexedDB/#request-open-request>
/// Used here to implement the
/// <https://w3c.github.io/IndexedDB/#connection-queue>
#[derive(MallocSizeOf)]
enum OpenRequest {
    Open {
        /// The callback used to send a result to script.
        sender: GenericCallback<ConnectionMsg>,

        /// The name of the database.
        db_name: String,

        /// Optionnaly, a requested db version.
        /// Note: when the open algorithm starts, this will be mutated and set to something as per the algo.
        version: Option<u64>,

        /// <https://w3c.github.io/IndexedDB/#request-processed-flag>
        processed: bool,

        /// Optionally, a version pending upgrade.
        pending_upgrade: Option<VersionUpgrade>,

        /// This request is pending on these connections to close.
        pending_close: HashSet<Uuid>,

        /// This request is pending on these connections to fire a versionchange event.
        /// Note: This starts as equal to `pending_close`, but when all events have fired,
        /// not all connections need to have closed, in which case the `blocked` event
        /// is fired on this request.
        pending_versionchange: HashSet<Uuid>,

        id: Uuid,

        /// <https://storage.spec.whatwg.org/#storage-proxy-map>
        proxy_map: StorageProxyMap,
    },
    Delete {
        /// The callback used to send a result to script.
        sender: GenericCallback<BackendResult<u64>>,

        _origin: ImmutableOrigin,

        /// The name of the database.
        /// Note: will be used when the full spec is implemented.
        db_name: String,

        /// <https://w3c.github.io/IndexedDB/#request-processed-flag>
        processed: bool,

        id: Uuid,

        /// <https://storage.spec.whatwg.org/#storage-proxy-map>
        proxy_map: StorageProxyMap,
    },
}

impl OpenRequest {
    fn get_id(&self) -> Uuid {
        let id = match self {
            OpenRequest::Open {
                sender: _,
                db_name: _,
                version: _,
                processed: _,
                pending_upgrade: _,
                pending_close: _,
                pending_versionchange: _,
                id,
                proxy_map: _,
            } => id,
            OpenRequest::Delete {
                sender: _,
                _origin: _,
                db_name: _,
                processed: _,
                proxy_map: _,
                id,
            } => id,
        };
        *id
    }

    fn is_open(&self) -> bool {
        match self {
            OpenRequest::Open {
                sender: _,
                db_name: _,
                version: _,
                processed: _,
                pending_upgrade: _,
                pending_close: _,
                pending_versionchange: _,
                id: _,
                proxy_map: _,
            } => true,
            OpenRequest::Delete {
                sender: _,
                _origin: _,
                db_name: _,
                processed: _,
                proxy_map: _,
                id: _,
            } => false,
        }
    }

    /// An open request remains pending until it has been processed,
    /// and while waiting on upgrade completion or other connections.
    fn is_pending(&self) -> bool {
        match self {
            OpenRequest::Open {
                sender: _,
                db_name: _,
                version: _,
                processed,
                pending_upgrade,
                pending_close,
                pending_versionchange,
                id: _,
                proxy_map: _,
            } => {
                !processed ||
                    pending_upgrade.is_some() ||
                    !pending_close.is_empty() ||
                    !pending_versionchange.is_empty()
            },
            OpenRequest::Delete {
                sender: _,
                _origin: _,
                db_name: _,
                processed,
                id: _,
                proxy_map: _,
            } => !processed,
        }
    }

    /// Abort the open request,
    /// optionally returning a version to revert to.
    fn abort(&self) -> Option<VersionUpgrade> {
        match self {
            OpenRequest::Open {
                sender,
                db_name,
                version: _,
                processed: _,
                pending_close: _,
                pending_versionchange: _,
                pending_upgrade,
                id,
                proxy_map: _,
            } => {
                if sender
                    .send(ConnectionMsg::AbortError {
                        name: db_name.clone(),
                        id: *id,
                    })
                    .is_err()
                {
                    error!("Failed to send ConnectionMsg::Connection to script.");
                };
                pending_upgrade.clone()
            },
            OpenRequest::Delete {
                sender,
                _origin: _,
                db_name: _,
                processed: _,
                id: _,
                proxy_map: _,
            } => {
                if sender.send(Err(BackendError::DbNotFound)).is_err() {
                    error!("Failed to send result of database delete to script.");
                };
                None
            },
        }
    }
}

#[derive(Clone, MallocSizeOf)]
struct VersionUpgrade {
    old: u64,
    new: u64,
    transaction: u64,
    object_stores: Vec<(i64, IndexedDBObjectStore)>,
}

/// <https://w3c.github.io/IndexedDB/#connection>
#[derive(MallocSizeOf)]
struct Connection {
    /// <https://w3c.github.io/IndexedDB/#connection-close-pending-flag>
    close_pending: bool,

    /// The callback used to send a result to script.
    sender: GenericCallback<ConnectionMsg>,
}

struct IndexedDBManager {
    port: GenericReceiver<IndexedDBThreadMsg>,
    manager_sender: GenericSender<IndexedDBThreadMsg>,
    databases: HashMap<IndexedDBDescription, IndexedDBEnvironment<RedbEngine>>,
    thread_pool: Arc<ThreadPool>,

    /// A global counter to produce unique transaction ids.
    /// TODO: remove once db connections lifecyle is managed.
    /// A global counter is only necessary because of how deleting a db currently
    /// does not wait for connection to close and transactions to finish.
    serial_number_counter: u64,

    /// <https://w3c.github.io/IndexedDB/#connection-queue>
    connection_queues: HashMap<IndexedDBDescription, VecDeque<OpenRequest>>,

    /// <https://w3c.github.io/IndexedDB/#connection>
    connections: HashMap<IndexedDBDescription, HashMap<Uuid, Connection>>,

    /// The aborted upgrades that are undone once the batch of their transaction
    /// that is running ends. Until then, the connection queues of their
    /// databases wait.
    upgrades_to_revert: HashMap<IndexedDBDescription, (VersionUpgrade, StorageProxyMap)>,

    /// Opens the credential store that holds the databases' key.
    open_keyring: OpenKeyring,

    /// Whether the databases are in client storage that is removed when the
    /// browser exits, and so need no key in the credential store.
    temporary: bool,
}

impl IndexedDBManager {
    fn new(
        port: GenericReceiver<IndexedDBThreadMsg>,
        manager_sender: GenericSender<IndexedDBThreadMsg>,
        open_keyring: OpenKeyring,
        temporary: bool,
    ) -> IndexedDBManager {
        debug!("New indexedDBManager");

        IndexedDBManager {
            port,
            manager_sender,
            open_keyring,
            temporary,
            databases: HashMap::new(),
            thread_pool: ThreadPool::global(),
            serial_number_counter: 0,
            connection_queues: Default::default(),
            connections: Default::default(),
            upgrades_to_revert: Default::default(),
        }
    }
}

impl IndexedDBManager {
    fn start(&mut self) {
        loop {
            // FIXME:(arihant2math) No message *most likely* means that
            // the ipc sender has been dropped, so we break the look
            let message = match self.port.recv() {
                Ok(msg) => msg,
                Err(ReceiveError::Disconnected) => {
                    break;
                },
                Err(e) => {
                    warn!("Error in IndexedDB thread: {e:?}");
                    continue;
                },
            };
            trace!("got message: {:?}", message);
            if self.handle_message(message).is_break() {
                break;
            }
        }
    }

    /// Handle `message`, and break if it ends this thread.
    fn handle_message(&mut self, message: IndexedDBThreadMsg) -> ControlFlow<()> {
        match message {
            IndexedDBThreadMsg::Sync(SyncOperation::Exit(sender)) => {
                let _ = sender.send(());
                return ControlFlow::Break(());
            },
            IndexedDBThreadMsg::Sync(operation) => {
                self.handle_sync_operation(operation);
            },
            IndexedDBThreadMsg::Async(
                origin,
                db_name,
                store_name,
                txn,
                _request_id,
                mode,
                operation,
            ) => {
                if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                    // Queues an operation for a transaction without starting it
                    db.queue_operation(&store_name, txn, mode, operation);
                    db.schedule_transactions(origin, &db_name);
                }
            },
            IndexedDBThreadMsg::EngineTxnBatchComplete {
                origin,
                db_name,
                txn,
                stopped,
            } => {
                let key = IndexedDBDescription {
                    origin: origin.clone(),
                    name: db_name.clone(),
                };
                if self
                    .upgrades_to_revert
                    .get(&key)
                    .is_some_and(|(upgrade, _)| upgrade.transaction == txn) &&
                    let Some((upgrade, proxy_map)) = self.upgrades_to_revert.remove(&key)
                {
                    if let Some(db) = self.databases.get_mut(&key) {
                        // Answer an abort that waited for the batch too.
                        db.abort(&origin, &db_name, txn);
                    }
                    self.revert_aborted_upgrade(&key, &upgrade, &proxy_map);
                    self.advance_connection_queue(key);
                    return ControlFlow::Continue(());
                }

                let should_notify = self
                    .get_database_mut(origin.clone(), db_name.clone())
                    .is_some_and(|db| {
                        // Decide which running flag to clear based on txn mode.
                        let mode = db.transactions.get(&txn).map(|t| t.mode.clone());

                        match mode {
                            Some(IndexedDBTxnMode::Readonly) => {
                                db.running_readonly.remove(&txn);
                            },
                            Some(_) if db.running_readwrite == Some(txn) => {
                                db.running_readwrite = None;
                            },
                            Some(_) => {},
                            None => {
                                // txn might have been aborted/removed; nothing to clear
                            },
                        }

                        if let Some(requests) = stopped {
                            db.await_put(txn, requests);
                        }

                        if db.abort(&origin, &db_name, txn) {
                            return false;
                        }

                        // If more requests were queued while this batch was running,
                        // schedule again now.
                        db.schedule_transactions(origin.clone(), &db_name);
                        db.can_notify_txn_maybe_commit(txn)
                    });

                if should_notify {
                    self.handle_sync_operation(SyncOperation::TxnMaybeCommit {
                        origin,
                        db_name,
                        txn,
                    });
                }
            },
            IndexedDBThreadMsg::CollectMemoryReport(sender) => {
                let reports = self.collect_memory_reports();
                sender.send(ProcessReports::new(reports));
            },
            IndexedDBThreadMsg::AsyncSchemaOperation {
                origin,
                database_name,
                store_name,
                operation,
                transaction_serial_number,
            } => {
                if let Some(database) = self.get_database_mut(origin.clone(), database_name.clone())
                {
                    // Queues an operation for a transaction without starting it
                    database.queue_operation(
                        &store_name,
                        transaction_serial_number,
                        IndexedDBTxnMode::Versionchange,
                        AsyncOperation::Schema(operation),
                    );
                    database.schedule_transactions(origin, &database_name);
                } else {
                    operation.notify_error(BackendError::DbNotFound);
                }
            },
        }
        ControlFlow::Continue(())
    }

    fn dispatch_txn_maybe_commit(&self, origin: ImmutableOrigin, db_name: String, txn: u64) {
        let key = IndexedDBDescription {
            origin,
            name: db_name.clone(),
        };
        let Some(connections) = self.connections.get(&key) else {
            return;
        };
        for connection in connections.values() {
            if connection.close_pending {
                continue;
            }
            let _ = connection.sender.send(ConnectionMsg::TxnMaybeCommit {
                db_name: db_name.clone(),
                txn,
            });
        }
    }

    fn handle_txn_maybe_commit(&mut self, origin: ImmutableOrigin, db_name: String, txn: u64) {
        let key = IndexedDBDescription {
            origin: origin.clone(),
            name: db_name.clone(),
        };
        let (callbacks, result) = {
            let Some(db) = self.databases.get_mut(&key) else {
                return;
            };
            if !db.can_commit_now(txn) {
                return;
            }
            let callbacks = db.take_pending_commit_callbacks(txn);
            if callbacks.is_empty() {
                (callbacks, Ok(()))
            } else {
                let result = db.commit(txn);
                (callbacks, result)
            }
        };

        if callbacks.is_empty() {
            self.dispatch_txn_maybe_commit(origin, db_name, txn);
            return;
        }

        for callback in callbacks {
            if callback
                .send(TxnCompleteMsg {
                    origin: origin.clone(),
                    db_name: db_name.clone(),
                    txn,
                    result: result.clone(),
                })
                .is_err()
            {
                error!(
                    "Failed to send deferred commit completion for db '{}' txn {}.",
                    db_name, txn
                );
            }
        }
    }

    /// Handle when an upgrade transaction finishes in script.
    fn handle_upgrade_transaction_finished(
        &mut self,
        name: String,
        origin: ImmutableOrigin,
        txn: u64,
        committed: bool,
    ) {
        let key = IndexedDBDescription {
            name: name.clone(),
            origin: origin.clone(),
        };

        if committed {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(false, "A connection queue should exist.");
            };
            let Some(front) = queue.front() else {
                return debug_assert!(false, "A pending open request should exist.");
            };
            let OpenRequest::Open {
                pending_upgrade: Some(pending_upgrade),
                ..
            } = front
            else {
                return;
            };
            if pending_upgrade.transaction != txn {
                return;
            }

            // What the upgrade wrote is not kept unless it is made durable.
            let finished = match self.databases.get(&key) {
                Some(db) => db.engine.finish_upgrade(true).map_err(BackendError::from),
                None => Err(BackendError::DbNotFound),
            };
            if let Err(error) = finished {
                error!("Failed to commit an IndexedDB upgrade: {error:?}");
                self.fail_open_request(&key, error);
                if self.maybe_remove_front_from_queue(&key) {
                    self.advance_connection_queue(key);
                }
                return;
            }

            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return;
            };
            let Some(open_request) = queue.pop_front() else {
                return;
            };
            let OpenRequest::Open {
                sender,
                db_name,
                version: _,
                processed: _,
                pending_upgrade: Some(pending_upgrade),
                pending_close: _,
                pending_versionchange: _,
                id,
                proxy_map: _,
            } = open_request
            else {
                return;
            };
            let VersionUpgrade { new, .. } = pending_upgrade;
            let object_store_names = self
                .databases
                .get(&key)
                .and_then(|db| db.object_store_names().ok())
                .unwrap_or_default();
            if sender
                .send(ConnectionMsg::Connection {
                    id,
                    name: db_name,
                    version: new,
                    upgraded: true,
                    object_store_names,
                })
                .is_err()
            {
                error!("Failed to send ConnectionMsg::Connection to script.");
            };

            self.advance_connection_queue(key);
            return;
        }

        let (request_id, proxy_map) = {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(false, "A connection queue should exist.");
            };
            let Some(front) = queue.front() else {
                return debug_assert!(false, "A pending open request should exist.");
            };
            let OpenRequest::Open {
                pending_upgrade: Some(pending_upgrade),
                id,
                proxy_map,
                ..
            } = front
            else {
                return;
            };
            if pending_upgrade.transaction != txn {
                return;
            }
            (*id, (*proxy_map).clone())
        };

        self.abort_pending_upgrade(name, request_id, origin, &proxy_map);
    }

    /// Run the next open request in the queue.
    fn advance_connection_queue(&mut self, key: IndexedDBDescription) {
        if self.upgrades_to_revert.contains_key(&key) {
            // The queue advances once the upgrade is undone.
            return;
        }
        loop {
            let is_open = {
                let Some(queue) = self.connection_queues.get_mut(&key) else {
                    return;
                };
                if queue.is_empty() {
                    return;
                }
                queue.front().expect("Queue is not empty.").is_open()
            };

            if is_open {
                self.open_database(key.clone());
            } else {
                self.delete_database(key.clone());
            }

            let was_pruned = self.maybe_remove_front_from_queue(&key);

            if !was_pruned {
                // Note: requests to delete a database are, at this point in the implementation,
                // done in one step; so we can continue on to the next request.
                // Request to open a connection consists of multiple async steps, so we must break if
                // it is still pending.
                break;
            }
        }
    }

    /// Remove the record at the front if it is not pending.
    fn maybe_remove_front_from_queue(&mut self, key: &IndexedDBDescription) -> bool {
        let (is_empty, was_pruned) = {
            let Some(queue) = self.connection_queues.get_mut(key) else {
                debug_assert!(false, "A connection queue should exist.");
                return false;
            };
            let mut pruned = false;
            let front_is_pending = queue.front().map(|record| record.is_pending());
            if let Some(is_pending) = front_is_pending &&
                !is_pending
            {
                queue.pop_front().expect("Queue has a non-pending item.");
                pruned = true
            }
            (queue.is_empty(), pruned)
        };
        if is_empty {
            self.connection_queues.remove(key);
        }
        was_pruned
    }

    fn remove_connection(&mut self, key: &IndexedDBDescription, id: &Uuid) {
        let is_empty = {
            let Some(connections) = self.connections.get_mut(key) else {
                return debug!("Connection already removed.");
            };
            connections.remove(id);
            connections.is_empty()
        };

        if is_empty {
            self.connections.remove(key);
        }
    }

    /// Undo `upgrade`, which was aborted, once the batch of its transaction that
    /// is running, if any, ends: what that writes must be undone too. The
    /// connection queue of `key` does not advance until then.
    fn start_reverting_upgrade(
        &mut self,
        key: &IndexedDBDescription,
        upgrade: VersionUpgrade,
        proxy_map: &StorageProxyMap,
    ) {
        if let Some(db) = self.databases.get_mut(key) &&
            db.is_running(upgrade.transaction)
        {
            // Nothing the transaction still has queued may run.
            db.drop_queued_requests(upgrade.transaction);
            self.upgrades_to_revert
                .insert(key.clone(), (upgrade, proxy_map.clone()));
            return;
        }
        self.revert_aborted_upgrade(key, &upgrade, proxy_map);
    }

    /// Revert the backing database state after aborting an upgrade transaction.
    ///
    /// <https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction>
    /// IndexedDB §5.8 step 3 restores the previous version, or `0` if the database
    /// was newly created. Step 4 restores the previous object store set, or the
    /// empty set if the database was newly created. Servo eagerly creates the
    /// backing database with version `0` and no stores during open, so aborting
    /// that first upgrade must roll back to the pre-creation state by deleting the
    /// placeholder backing store entirely.
    ///
    /// Related: <https://github.com/servo/servo/pull/42998>
    fn revert_aborted_upgrade(
        &mut self,
        key: &IndexedDBDescription,
        upgrade: &VersionUpgrade,
        proxy_map: &StorageProxyMap,
    ) {
        if upgrade.old == 0 {
            if let Some(db) = self.databases.remove(key) {
                // Note: ensure db is dropped before deleting directory,
                // to get around windows file locks.
                drop(db);
                let response = proxy_map
                    .handle
                    .delete_database(proxy_map.bottle_id, key.name.clone())
                    .recv();
                if response.is_err() {
                    error!("Failed to communicate with client storage.");
                    return;
                }
                if response.unwrap().is_err() {
                    error!("Failed to delete database {:?}", key.name);
                }
            }
            return;
        }

        let Some(db) = self.databases.get_mut(key) else {
            return debug_assert!(false, "Db should have been created");
        };
        db.finish_transaction(upgrade.transaction);
        // Go back to where the upgrade began. Restoring the version and the object
        // stores below then changes nothing, unless that failed.
        if let Err(error) = db.engine.finish_upgrade(false) {
            // The database is closed, as when an open request fails. The engine
            // then discards what the upgrade wrote, so the next request opens
            // the database again as it was before the upgrade.
            error!("Failed to undo an IndexedDB upgrade, closing the database: {error:?}");
            self.databases.remove(key);
            return;
        }
        let res = db.set_version(upgrade.old);
        debug_assert!(res.is_ok(), "Setting a db version should not fail.");

        // Step 4. Set connection’s object store set to the set of object stores
        // in database if database previously existed, or the empty set if
        // database was newly created.
        let res = db.restore_object_stores(&upgrade.object_stores);
        debug_assert!(res.is_ok(), "Restoring object stores should not fail.");
    }

    /// Aborting the current upgrade for an origin.
    /// <https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction>
    fn abort_pending_upgrade(
        &mut self,
        name: String,
        id: Uuid,
        origin: ImmutableOrigin,
        proxy_map: &StorageProxyMap,
    ) {
        let key = IndexedDBDescription { name, origin };
        let upgrade = {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(
                    false,
                    "There should be a connection queue for the aborted upgrade."
                );
            };
            let Some(open_request) = queue.pop_front() else {
                return debug_assert!(false, "There should be an open request to upgrade.");
            };
            if open_request.get_id() != id {
                return debug_assert!(
                    false,
                    "Open request to abort should be at the head of the queue."
                );
            }
            open_request.abort()
        };
        if let Some(upgrade) = upgrade {
            self.start_reverting_upgrade(&key, upgrade, proxy_map);
        }

        self.remove_connection(&key, &id);

        self.advance_connection_queue(key);
    }

    /// Aborting all upgrades for an origin
    // https://w3c.github.io/IndexedDB/#abort-an-upgrade-transaction
    /// Note: this only reverts the version at this point.
    fn abort_pending_upgrades(
        &mut self,
        pending_upgrades: HashMap<String, HashSet<Uuid>>,
        origin: ImmutableOrigin,
        proxy_map: StorageProxyMap,
    ) {
        for (name, ids) in pending_upgrades.into_iter() {
            let mut upgrade_to_revert: Option<VersionUpgrade> = None;
            let key = IndexedDBDescription {
                name,
                origin: origin.clone(),
            };
            for id in ids.iter() {
                self.remove_connection(&key, id);
            }
            let (front_removed, queue_has_remaining) = {
                let Some(queue) = self.connection_queues.get_mut(&key) else {
                    continue;
                };
                let front_removed = queue
                    .front()
                    .is_some_and(|open_request| ids.contains(&open_request.get_id()));
                queue.retain_mut(|open_request| {
                    if ids.contains(&open_request.get_id()) {
                        let upgrade = open_request.abort();
                        if upgrade_to_revert.is_none() &&
                            let Some(upgrade) = upgrade
                        {
                            upgrade_to_revert = Some(upgrade);
                        }
                        false
                    } else {
                        true
                    }
                });
                let is_empty = queue.is_empty();
                if is_empty {
                    self.connection_queues.remove(&key);
                }
                (front_removed, !is_empty)
            };
            if let Some(upgrade) = upgrade_to_revert {
                self.start_reverting_upgrade(&key, upgrade, &proxy_map);
            }
            if front_removed && queue_has_remaining {
                self.advance_connection_queue(key);
            }
        }
    }

    /// <https://w3c.github.io/IndexedDB/#open-a-database-connection>
    fn open_a_database_connection(
        &mut self,
        sender: GenericCallback<ConnectionMsg>,
        origin: ImmutableOrigin,
        db_name: String,
        version: Option<u64>,
        id: Uuid,
        proxy_map: StorageProxyMap,
    ) {
        let key = IndexedDBDescription {
            name: db_name.clone(),
            origin,
        };
        let open_request = OpenRequest::Open {
            sender,
            db_name,
            version,
            processed: false,
            pending_close: Default::default(),
            pending_versionchange: Default::default(),
            pending_upgrade: None,
            id,
            proxy_map,
        };
        let should_continue = {
            // Step 1: Let queue be the connection queue for storageKey and name.
            let queue = self.connection_queues.entry(key.clone()).or_default();

            // Step 2: Add request to queue.
            queue.push_back(open_request);
            queue.len() == 1 && !self.upgrades_to_revert.contains_key(&key)
        };

        // Step 3: Wait until all previous requests in queue have been processed.
        if should_continue {
            self.open_database(key.clone());
            self.maybe_remove_front_from_queue(&key);
        }
    }

    fn get_database(
        &self,
        origin: ImmutableOrigin,
        db_name: String,
    ) -> Option<&IndexedDBEnvironment<RedbEngine>> {
        let idb_description = IndexedDBDescription {
            origin,
            name: db_name,
        };

        self.databases.get(&idb_description)
    }

    fn get_database_mut(
        &mut self,
        origin: ImmutableOrigin,
        db_name: String,
    ) -> Option<&mut IndexedDBEnvironment<RedbEngine>> {
        let idb_description = IndexedDBDescription {
            origin,
            name: db_name,
        };

        self.databases.get_mut(&idb_description)
    }

    /// Steps 3 to 8 of <https://w3c.github.io/IndexedDB/#upgrade-a-database>,
    /// which change `db`: start upgrade transaction `transaction` to
    /// `new_version`. Returns its scope, the old version and the object stores,
    /// to go back to if it aborts.
    fn start_upgrade(
        db: &mut IndexedDBEnvironment<RedbEngine>,
        transaction: u64,
        new_version: u64,
    ) -> Result<BeforeUpgrade, BackendError> {
        // Step 3: Set transaction’s scope to connection’s object store set.
        let scope = db.object_store_names().map_err(BackendError::DbErr)?;

        // Step 7: Let old version be db’s version.
        let old_version = db.version()?;
        let object_stores = db.object_stores().map_err(BackendError::DbErr)?;

        // Everything the upgrade changes, from here on, is undone if it aborts.
        db.engine.begin_upgrade()?;

        // Step 8: Set db’s version to version. This change is considered part of the
        // transaction, and so if the transaction is aborted, this change is reverted.
        if let Err(error) = db.set_version(new_version) {
            if let Err(error) = db.engine.finish_upgrade(false) {
                error!("Failed to undo an IndexedDB upgrade: {error:?}");
            }
            return Err(BackendError::DbErr(error));
        }

        // Step 4: Set db’s upgrade transaction to transaction.
        // Backend tracks the active upgrade transaction in `pending_upgrade`.
        //
        // Step 5: Set transaction’s state to inactive.
        // Step 6: Start transaction.
        // Backend transactions are started by the scheduler when requests are queued;
        // newly created upgrade transactions are therefore initially inactive.
        db.register_transaction(transaction, IndexedDBTxnMode::Versionchange, scope.clone());
        Ok((scope, old_version, object_stores))
    }

    /// Fail the open request at the front of the queue of `key`, whose
    /// connection was made, with `error`.
    ///
    /// The database is closed, so the next request opens it again: after an
    /// error, its storage may refuse every write until then.
    fn fail_open_request(&mut self, key: &IndexedDBDescription, error: BackendError) {
        self.databases.remove(key);
        let Some(OpenRequest::Open {
            sender,
            db_name,
            processed,
            pending_upgrade,
            id,
            ..
        }) = self
            .connection_queues
            .get_mut(key)
            .and_then(|queue| queue.front_mut())
        else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        *processed = true;
        *pending_upgrade = None;
        let id = *id;
        if sender
            .send(ConnectionMsg::DatabaseError {
                id,
                name: db_name.clone(),
                error,
            })
            .is_err()
        {
            debug!("Script exit during indexeddb database open");
        }
        self.remove_connection(key, &id);
    }

    /// <https://w3c.github.io/IndexedDB/#upgrade-a-database>
    /// To upgrade a database with connection (a connection),
    /// a new version, and a request, run these steps:
    fn upgrade_database(&mut self, key: IndexedDBDescription, new_version: u64) {
        // Step 2: Let transaction be a new upgrade transaction with connection used as connection.
        let transaction = self.serial_number_counter;
        self.serial_number_counter += 1;

        // Step 1: Let db be connection’s database.
        let started = match self.databases.get_mut(&key) {
            Some(db) => Self::start_upgrade(db, transaction, new_version),
            None => Err(BackendError::DbNotFound),
        };
        let (scope, old_version, object_stores) = match started {
            Ok(started) => started,
            Err(error) => {
                error!("Failed to begin an IndexedDB upgrade: {error:?}");
                return self.fail_open_request(&key, error);
            },
        };

        let Some(queue) = self.connection_queues.get_mut(&key) else {
            return debug_assert!(false, "A connection queue should exist.");
        };
        let Some(open_request) = queue.front_mut() else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        let OpenRequest::Open {
            sender,
            db_name,
            version: _,
            processed,
            id,
            pending_close: _,
            pending_versionchange: _,
            pending_upgrade,
            proxy_map: _,
        } = open_request
        else {
            return;
        };

        // Step 9: Set request’s processed flag to true.
        *processed = true;
        let _ = pending_upgrade.insert(VersionUpgrade {
            old: old_version,
            new: new_version,
            transaction,
            object_stores,
        });

        // Step 10: Queue a database task to run these steps.
        if sender
            .send(ConnectionMsg::Upgrade {
                id: *id,
                name: db_name.clone(),
                version: new_version,
                old_version,
                transaction,
                object_store_names: scope,
            })
            .is_err()
        {
            error!("Couldn't queue task for indexeddb upgrade event.");
        }

        // Step 11: Wait for transaction to finish.
        // Queue progression remains blocked while `pending_upgrade` is set.
    }

    /// <https://w3c.github.io/IndexedDB/#open-a-database-connection>
    fn handle_version_change_done(
        &mut self,
        name: String,
        from_id: Uuid,
        old_version: u64,
        origin: ImmutableOrigin,
    ) {
        let key = IndexedDBDescription {
            name: name.clone(),
            origin,
        };
        let (can_upgrade, version) = {
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return debug_assert!(false, "A connection queue should exist.");
            };
            let Some(open_request) = queue.front_mut() else {
                return debug_assert!(false, "An open request should be in the queue.");
            };
            let OpenRequest::Open {
                sender,
                db_name: _,
                version,
                id,
                pending_upgrade: _,
                processed: _,
                pending_versionchange,
                pending_close,
                proxy_map: _,
            } = open_request
            else {
                return debug_assert!(
                    false,
                    "An request to open a connection should be in the queue."
                );
            };
            debug_assert!(
                pending_versionchange.contains(&from_id),
                "The open request should be pending on the versionchange event for the connection sending the message."
            );

            pending_versionchange.remove(&from_id);

            // Step 10.3: Wait for all of the events to be fired.
            if !pending_versionchange.is_empty() {
                return;
            }

            let Some(version) = *version else {
                return debug_assert!(
                    false,
                    "An upgrade version should have been determined by now."
                );
            };

            // Step 10.4: If any of the connections in openConnections are still not closed,
            // queue a database task to fire a version change event named blocked
            // at request with db’s version and version.
            if !pending_close.is_empty() &&
                sender
                    .send(ConnectionMsg::Blocked {
                        name,
                        id: *id,
                        version,
                        old_version,
                    })
                    .is_err()
            {
                return debug!("Script exit during indexeddb database open");
            }

            (pending_close.is_empty(), version)
        };

        // Step 10.5: Wait until all connections in openConnections are closed.
        // Note: if we still need to wait, the algorithm will continue in the handling of the close message.
        if can_upgrade {
            // Step 10.6: Run upgrade a database using connection, version and request.
            self.upgrade_database(key.clone(), version);

            let was_pruned = self.maybe_remove_front_from_queue(&key);
            if was_pruned {
                self.advance_connection_queue(key);
            }
        }
    }

    /// <https://w3c.github.io/IndexedDB/#open-a-database-connection>
    /// The part where the open request is ready for processing.
    fn open_database(&mut self, key: IndexedDBDescription) {
        let Some(queue) = self.connection_queues.get_mut(&key) else {
            return debug_assert!(false, "A connection queue should exist.");
        };
        let Some(open_request) = queue.front_mut() else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        let OpenRequest::Open {
            sender,
            db_name,
            version,
            id,
            processed,
            pending_upgrade: _pending_upgrade,
            pending_close,
            pending_versionchange,
            proxy_map,
        } = open_request
        else {
            return debug_assert!(
                false,
                "An request to open a connection should be in the queue."
            );
        };

        let requested_version = *version;

        // Step 4: Let db be the database named name in origin, or null otherwise.
        let db_version = match self.databases.entry(key.clone()) {
            Entry::Vacant(e) => {
                // Step 5: If version is undefined, let version be 1 if db is null, or db’s version otherwise.
                // Note: done below with the zero as first tuple item.

                // https://www.w3.org/TR/IndexedDB/#open-a-database-connection
                // Step 6: If db is null, let db be a new database
                // with name name, version 0 (zero), and with no object stores.
                // If this fails for any reason, return an appropriate error
                // (e.g. a "QuotaExceededError" or "UnknownError" DOMException).
                let Ok(response) = proxy_map
                    .handle
                    .create_database(proxy_map.bottle_id, db_name.clone())
                    .recv()
                else {
                    if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                        id: *id,
                        name: db_name.clone(),
                        error: BackendError::DbErr(
                            "Failed to communicate with client storage.".to_string(),
                        ),
                    }) {
                        debug!("Script exit during indexeddb database open {:?}", e);
                    }
                    return;
                };
                let (path, created) = match response {
                    Ok((path, created)) => (path, created),
                    Err(err) => {
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error: BackendError::DbErr(format!("{err:?}")),
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        return;
                    },
                };
                let engine = match RedbEngine::new(
                    (self.open_keyring)(),
                    path,
                    created,
                    self.temporary,
                    self.thread_pool.clone(),
                ) {
                    Ok(engine) => engine,
                    Err(err) => {
                        let error = BackendError::from(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };
                let created_db_path = engine.created_db_path();
                let db = IndexedDBEnvironment::new(engine, self.manager_sender.clone());
                let db_version = match db.version() {
                    Ok(version) => version,
                    Err(err) => {
                        let error = BackendError::from(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };

                *version = if created_db_path {
                    Some(requested_version.unwrap_or(1))
                } else {
                    Some(requested_version.unwrap_or(db_version))
                };

                e.insert(db);
                db_version
            },
            Entry::Occupied(db) => {
                let db_version = match db.get().version() {
                    Ok(version) => version,
                    Err(err) => {
                        let error = BackendError::from(err);
                        if let Err(e) = sender.send(ConnectionMsg::DatabaseError {
                            id: *id,
                            name: db_name.clone(),
                            error,
                        }) {
                            debug!("Script exit during indexeddb database open {:?}", e);
                        }
                        *processed = true;
                        return;
                    },
                };
                // Step 5: If version is undefined, let version be 1 if db is null, or db’s version otherwise.
                *version = Some(requested_version.unwrap_or(db_version));
                db_version
            },
        };

        let Some(version) = *version else {
            return debug_assert!(
                false,
                "An upgrade version should have been determined by now."
            );
        };

        // Step 7: If db’s version is greater than version,
        // return a newly created "VersionError" DOMException
        // and abort these steps.
        if version < db_version {
            if sender
                .send(ConnectionMsg::VersionError {
                    name: db_name.clone(),
                    id: *id,
                })
                .is_err()
            {
                debug!("Script exit during indexeddb database open");
            }
            *processed = true;
            return;
        }

        // Step 8: Let connection be a new connection to db.
        // Step 9: Set connection’s version to version.
        let connection = Connection {
            close_pending: false,
            sender: sender.clone(),
        };
        let entry = self.connections.entry(key.clone()).or_default();
        entry.insert(*id, connection);

        // Step 10: If db’s version is less than version, then:
        if db_version < version {
            // Step 10.1: Let openConnections be the set of all connections,
            // except connection, associated with db.
            let open_connections = entry
                .iter_mut()
                .filter(|(other_id, conn)| !conn.close_pending && *other_id != id);
            for (id_to_close, conn) in open_connections {
                // Step 10.2: For each entry of openConnections
                // queue a database task to fire a version change event
                // named versionchange at entry with db’s version and version.
                if conn
                    .sender
                    .send(ConnectionMsg::VersionChange {
                        name: db_name.clone(),
                        id: *id_to_close,
                        version,
                        old_version: db_version,
                    })
                    .is_err()
                {
                    error!("Failed to send ConnectionMsg::Connection to script.");
                };
                pending_close.insert(*id_to_close);
                pending_versionchange.insert(*id_to_close);
            }
            if !pending_close.is_empty() {
                // Step 10.3: Wait for all of the events to be fired.
                return;
            }

            // Step 10.6: Run upgrade a database using connection, version and request.
            self.upgrade_database(key, version);
            return;
        }

        // Step 11:
        let object_store_names = self
            .databases
            .get(&key)
            .and_then(|db| db.object_store_names().ok())
            .unwrap_or_default();
        *processed = true;
        if sender
            .send(ConnectionMsg::Connection {
                name: db_name.clone(),
                id: *id,
                version: db_version,
                upgraded: false,
                object_store_names,
            })
            .is_err()
        {
            error!("Failed to send ConnectionMsg::Connection to script.");
        };
    }

    /// <https://www.w3.org/TR/IndexedDB/#delete-a-database>
    /// The part adding the request to the connection queue.
    fn start_delete_database(
        &mut self,
        key: IndexedDBDescription,
        id: Uuid,
        proxy_map: StorageProxyMap,
        sender: GenericCallback<BackendResult<u64>>,
    ) {
        let open_request = OpenRequest::Delete {
            sender,
            _origin: key.origin.clone(),
            db_name: key.name.clone(),
            processed: false,
            proxy_map,
            id,
        };

        let should_continue = {
            // Step 1: Let queue be the connection queue for storageKey and name.
            let queue = self.connection_queues.entry(key.clone()).or_default();

            // Step 2: Add request to queue.
            queue.push_back(open_request);
            queue.len() == 1 && !self.upgrades_to_revert.contains_key(&key)
        };

        // Step 3: Wait until all previous requests in queue have been processed.
        if should_continue {
            self.delete_database(key.clone());
            self.maybe_remove_front_from_queue(&key);
        }
    }

    /// <https://www.w3.org/TR/IndexedDB/#delete-a-database>
    fn delete_database(&mut self, key: IndexedDBDescription) {
        let Some(queue) = self.connection_queues.get_mut(&key) else {
            return debug_assert!(false, "A connection queue should exist.");
        };
        let Some(open_request) = queue.front_mut() else {
            return debug_assert!(false, "An open request should be in the queue.");
        };
        let OpenRequest::Delete {
            sender,
            _origin: _,
            db_name,
            processed,
            id: _,
            proxy_map,
        } = open_request
        else {
            return debug_assert!(
                false,
                "An request to open a connection should be in the queue."
            );
        };

        // Step 4: Let db be the database named name in storageKey, if one exists. Otherwise, return 0 (zero).
        let version = if let Some(db) = self.databases.remove(&key) {
            // Step 5: Let openConnections be the set of all connections associated with db.
            // Step6: For each entry of openConnections that does not have its close pending flag set to true,
            // queue a database task to fire a version change event named versionchange
            // at entry with db’s version and null.
            // Step 7: Wait for all of the events to be fired.
            // Step 8: If any of the connections in openConnections are still not closed,
            // queue a database task to fire a version change event
            // named blocked at request with db’s version and null.
            // Step 9: Wait until all connections in openConnections are closed.
            // TODO: implement connections.

            // Step 10: Let version be db’s version.
            let res = db.version();
            let Ok(version) = res else {
                *processed = true;
                if sender
                    .send(BackendResult::Err(BackendError::DbErr(
                        res.unwrap_err().to_string(),
                    )))
                    .is_err()
                {
                    debug!("Script went away during pending database delete.");
                }
                return;
            };

            // Note: ensure db is dropped before deleting directory,
            // to get around windows file locks.
            drop(db);

            // Step 11: Delete db.
            // If this fails for any reason,
            // return an appropriate error (e.g. a QuotaExceededError, or an "UnknownError" DOMException).
            let Ok(response) = proxy_map
                .handle
                .delete_database(proxy_map.bottle_id, db_name.clone())
                .recv()
            else {
                if sender
                    .send(BackendResult::Err(BackendError::DbErr(
                        "Failed to communicate with client storage.".to_string(),
                    )))
                    .is_err()
                {
                    debug!("Script went away during pending database delete.");
                }
                return;
            };
            if let Err(err) = response {
                if sender
                    .send(BackendResult::Err(BackendError::DbErr(format!(
                        "Client storage error: {err:?}"
                    ))))
                    .is_err()
                {
                    debug!("Script went away during pending database delete.");
                }
                return;
            }
            version
        } else {
            0
        };

        // step 12: Return version.
        if sender.send(BackendResult::Ok(version)).is_err() {
            debug!("Script went away during pending database delete.");
        }

        *processed = true;
    }

    /// <https://w3c.github.io/IndexedDB/#closing-connection>
    fn close_database(&mut self, origin: ImmutableOrigin, id: Uuid, name: String) {
        // Step 1: Set connection’s close pending flag to true.
        // TODO: seems like a script only flag.

        // Step 2: If the forced flag is true,
        // then for each transaction created using connection
        // run abort a transaction with transaction and newly created "AbortError" DOMException.
        // Step 3: Wait for all transactions created using connection to complete.
        // Once they are complete, connection is closed.
        // TODO: transaction lifecycle.

        // Step 4: If the forced flag is true, then fire an event named close at connection.
        // TODO: implement, probably only on the script side of things.

        // Note: below we are continuing
        // <https://w3c.github.io/IndexedDB/#open-a-database-connection>
        // in the case that an open request is waiting for connections to close.
        let key = IndexedDBDescription { origin, name };
        let (can_upgrade, version) = {
            self.remove_connection(&key, &id);

            if self.upgrades_to_revert.contains_key(&key) {
                // The queue advances once the upgrade is undone.
                return;
            }
            let Some(queue) = self.connection_queues.get_mut(&key) else {
                return;
            };
            let Some(open_request) = queue.front_mut() else {
                return;
            };
            if let OpenRequest::Open {
                sender: _,
                db_name: _,
                version,
                id: _,
                processed: _,
                pending_upgrade,
                pending_versionchange,
                pending_close,
                proxy_map: _,
            } = open_request
            {
                pending_close.remove(&id);
                (
                    // Note: need to exclude requests that have already started upgrading.
                    pending_close.is_empty() &&
                        pending_versionchange.is_empty() &&
                        !pending_upgrade.is_some(),
                    *version,
                )
            } else {
                (false, None)
            }
        };

        // <https://w3c.github.io/IndexedDB/#open-a-database-connection>
        // Step 10.3: Wait for all of the events to be fired.
        // Step 10.5: Wait until all connections in openConnections are closed.
        // Note: both conditions must be checked here,
        // because that is the condition enabling the upgrade to proceed.
        if can_upgrade {
            // Step 10.6: Run upgrade a database using connection, version and request.
            let Some(version) = version else {
                return debug_assert!(
                    false,
                    "An upgrade version should have been determined by now."
                );
            };
            self.upgrade_database(key.clone(), version);

            let was_pruned = self.maybe_remove_front_from_queue(&key);
            if was_pruned {
                self.advance_connection_queue(key);
            }
        }
    }

    fn handle_sync_operation(&mut self, operation: SyncOperation) {
        match operation {
            SyncOperation::GetDatabases(sender, origin) => {
                // The in-parallel steps of https://www.w3.org/TR/IndexedDB/#dom-idbfactory-databases

                // Step 4.1 Let databases be the set of databases in storageKey.
                // If this cannot be determined for any reason,
                // then queue a database task to reject p with an appropriate error
                // (e.g. an "UnknownError" DOMException) and terminate these steps.
                // TODO: separate database and connection concepts.
                // For now using `self.databases`, which track connections.

                // Step 4.2: Let result be a new list.
                let info_list: Vec<DatabaseInfo> = self
                    .databases
                    .iter()
                    .filter_map(|(description, info)| {
                        // Step 4.3: For each db of databases:
                        if let Ok(version) = info.version() {
                            // Step 4.3.4: If db’s version is 0, then continue.
                            if version == 0 {
                                None
                            } else {
                                // Step 4.3.5: Let info be a new IDBDatabaseInfo dictionary.
                                // Step 4.3.6: Set info’s name dictionary member to db’s name.
                                // Step 4.3.7: Set info’s version dictionary member to db’s version.
                                // Step 4.3.8: Append info to result.
                                if description.origin == origin {
                                    Some(DatabaseInfo {
                                        name: description.name.clone(),
                                        version,
                                    })
                                } else {
                                    None
                                }
                            }
                        } else {
                            None
                        }
                    })
                    .collect();

                // IndexedDB `databases()` / "get a list of databases" returns the visible list;
                // filtering out non-user-visible entries must not turn success into an internal error.
                // https://w3c.github.io/IndexedDB/#dom-idbfactory-databases
                let result = Ok(info_list);

                // Step 4.4: Queue a database task to resolve p with result.
                if sender.send(result).is_err() {
                    debug!("Couldn't send SyncOperation::GetDatabases reply.");
                }
            },
            SyncOperation::CloseDatabase(origin, id, db_name) => {
                self.close_database(origin, id, db_name);
            },
            SyncOperation::OpenDatabase(sender, origin, db_name, version, id, proxy_map) => {
                self.open_a_database_connection(sender, origin, db_name, version, id, proxy_map);
            },
            SyncOperation::AbortPendingUpgrades {
                pending_upgrades,
                origin,
                proxy_map,
            } => {
                self.abort_pending_upgrades(pending_upgrades, origin, proxy_map);
            },
            SyncOperation::DeleteDatabase(callback, origin, db_name, proxy_map, id) => {
                let idb_description = IndexedDBDescription {
                    origin,
                    name: db_name,
                };
                self.start_delete_database(idb_description, id, proxy_map, callback);
            },
            SyncOperation::GetObjectStore(sender, origin, db_name, store_name) => {
                // FIXME:(arihant2math) Should we error out more aggressively here?
                let result = self.get_database(origin, db_name).map(|db| {
                    let key_generator_current_number = db.key_generator_current_number(&store_name);
                    IndexedDBObjectStore {
                        key_path: db.key_path(&store_name),
                        has_key_generator: key_generator_current_number.is_some(),
                        key_generator_current_number,
                        indexes: db.indexes(&store_name).unwrap_or_default(),
                        name: store_name,
                    }
                });
                let _ = sender.send(result.ok_or(BackendError::DbNotFound));
            },
            SyncOperation::Commit(callback, origin, db_name, txn) => {
                // https://w3c.github.io/IndexedDB/#commit-a-transaction
                // The reply is sent once the backend has written the transaction's changes, all
                // at once.
                if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                    if db.can_commit_now(txn) {
                        let result = db.commit(txn);
                        if callback
                            .send(TxnCompleteMsg {
                                origin: origin.clone(),
                                db_name: db_name.clone(),
                                txn,
                                result,
                            })
                            .is_err()
                        {
                            error!(
                                "Failed to send immediate commit completion for db '{}' txn {}.",
                                db_name, txn
                            );
                        }
                    } else {
                        db.queue_pending_commit_callback(txn, callback);
                    }
                    db.schedule_transactions(origin, &db_name);
                } else if callback
                    .send(TxnCompleteMsg {
                        origin,
                        db_name: db_name.clone(),
                        txn,
                        // If the database entry has already been removed, treat commit as a
                        // no-op success so script side completion does not spuriously abort.
                        result: Ok(()),
                    })
                    .is_err()
                {
                    error!(
                        "Failed to send commit completion for missing db '{}' txn {}.",
                        db_name, txn
                    );
                }
            },
            SyncOperation::Abort(abort_callback, origin, db_name, txn) => {
                self.handle_abort(abort_callback, origin, db_name, txn);
            },
            SyncOperation::UpgradeTransactionFinished {
                origin,
                db_name,
                txn,
                committed,
            } => {
                self.handle_upgrade_transaction_finished(db_name, origin, txn, committed);
            },
            SyncOperation::RequestHandled {
                origin,
                db_name,
                txn,
                request_id,
            } => {
                // https://w3c.github.io/IndexedDB/#transaction-lifecycl
                // The implementation must attempt to commit an inactive transaction
                // when all requests placed against the transaction have completed
                // and their returned results handled, no new requests have been
                // placed against the transaction, and the transaction has not been aborted

                let should_notify =
                    if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                        db.mark_request_handled(txn, request_id);
                        db.can_notify_txn_maybe_commit(txn)
                    } else {
                        false
                    };
                if should_notify {
                    self.handle_sync_operation(SyncOperation::TxnMaybeCommit {
                        origin,
                        db_name,
                        txn,
                    });
                }
            },
            SyncOperation::TxnMaybeCommit {
                origin,
                db_name,
                txn,
            } => {
                self.handle_txn_maybe_commit(origin, db_name, txn);
            },
            SyncOperation::TransactionFinished {
                origin,
                db_name,
                txn,
            } => {
                let maybe_commit_txns =
                    if let Some(db) = self.get_database_mut(origin.clone(), db_name.clone()) {
                        db.finish_transaction(txn);
                        db.schedule_transactions(origin.clone(), &db_name);
                        db.maybe_commit_candidates()
                    } else {
                        Vec::new()
                    };
                for candidate in maybe_commit_txns {
                    self.handle_txn_maybe_commit(origin.clone(), db_name.clone(), candidate);
                }
            },
            SyncOperation::CreateTransaction {
                sender,
                origin,
                db_name,
                mode,
                scope,
            } => {
                let key = IndexedDBDescription {
                    origin: origin.clone(),
                    name: db_name.clone(),
                };
                if let Some(db) = self.databases.get_mut(&key) {
                    let transaction_id = self.serial_number_counter;
                    self.serial_number_counter += 1;
                    db.register_transaction(transaction_id, mode, scope);
                    db.schedule_transactions(origin, &db_name);
                    let _ = sender.send(Ok(transaction_id));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::UpgradeVersion(sender, origin, db_name, _txn, version) => {
                if let Some(db) = self.get_database_mut(origin, db_name) {
                    if version > db.version().unwrap_or(0) {
                        let _ = db.set_version(version);
                    }
                    // erroring out if the version is not upgraded can be and non-replicable
                    let _ = sender.send(db.version().map_err(BackendError::from));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::Version(sender, origin, db_name) => {
                if let Some(db) = self.get_database(origin, db_name) {
                    let _ = sender.send(db.version().map_err(BackendError::from));
                } else {
                    let _ = sender.send(Err(BackendError::DbNotFound));
                }
            },
            SyncOperation::NotifyEndOfVersionChange {
                name,
                id,
                old_version,
                origin,
            } => {
                self.handle_version_change_done(name, id, old_version, origin);
            },
            SyncOperation::Exit(_) => {
                unreachable!("We must've already broken out of event loop.");
            },
        }
    }

    /// Handling for the `Abort` message which will call [`Self::abort`] if the transaction
    /// being aborted is not ongoing. If the transaction is in process, abort is delayed until
    /// the batch finishes.
    fn handle_abort(
        &mut self,
        abort_callback: GenericCallback<TxnCompleteMsg>,
        origin: ImmutableOrigin,
        database_name: String,
        transaction: u64,
    ) {
        let message = || TxnCompleteMsg {
            origin: origin.clone(),
            db_name: database_name.clone(),
            txn: transaction,
            result: Err(BackendError::Abort),
        };

        let Some(database) = self.get_database_mut(origin.clone(), database_name.clone()) else {
            // We didn't find the database, so just treat the transaction as aborted.
            if abort_callback.send(message()).is_err() {
                error!(
                    "Failed to send abort completion for database \
                    '{database_name}' transaction {transaction}.",
                );
            }
            return;
        };

        database
            .pending_abort_callbacks
            .entry(transaction)
            .or_default()
            .push(abort_callback);

        // If the transaction is running wait to abort until after it finishes to actually
        // abort.
        if database.running_readwrite == Some(transaction) ||
            database.running_readonly.contains(&transaction)
        {
            return;
        }

        database.abort(&origin, &database_name, transaction);
    }

    fn collect_memory_reports(&self) -> Vec<Report> {
        let mut reports = vec![];
        perform_memory_report(|ops| {
            reports.push(Report {
                path: path!["indexeddb"],
                kind: ReportKind::ExplicitJemallocHeapSize,
                size: self.connections.size_of(ops) +
                    self.databases.size_of(ops) +
                    self.connection_queues.size_of(ops),
            });
        });
        reports
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::storage::{ClientStorageThreadFactory, DataDirectory};
    use crate::storage_traits::client_storage::{
        ClientStorageThreadHandle, StorageIdentifier, StorageType,
    };
    use crate::storage_traits::indexeddb::{
        AsyncReadWriteOperation, AsyncSchemaOperation, IndexedDBKeyType, PutItemResult,
    };
    use crate::url::ServoUrl;

    #[test]
    fn test_restore_object_stores_removes_created_store_and_indexes() {
        let base_dir = tempfile::tempdir().expect("Failed to create temp dir");
        let thread_pool = ThreadPool::global();
        let engine = RedbEngine::new(
            Some(keyring_core::mock::Store::new().unwrap()),
            base_dir.path().to_path_buf(),
            true,
            false,
            thread_pool,
        )
        .unwrap();
        let (sender, _receiver) = generic_channel::channel().unwrap();
        let mut env = IndexedDBEnvironment::new(engine, sender);

        let object_stores = env.object_stores().unwrap();
        assert!(object_stores.is_empty());

        env.create_object_store("not_books", None, false).unwrap();
        env.create_index(
            "not_books",
            "not_by_author".to_string(),
            KeyPath::String("author".to_string()),
            false,
            false,
        )
        .unwrap();

        env.restore_object_stores(&object_stores).unwrap();

        assert_eq!(env.object_store_names().unwrap(), Vec::<String>::new());
    }

    /// The messages the callbacks of a test got.
    fn callback<T>() -> (GenericCallback<T>, mpsc::Receiver<T>)
    where
        T: for<'de> Deserialize<'de> + Serialize + Send + Sync + 'static,
    {
        let (sender, receiver) = mpsc::channel();
        let callback = GenericCallback::new(move |message: Result<T, _>| {
            let _ = sender.send(message.unwrap());
        })
        .unwrap();
        (callback, receiver)
    }

    /// A manager whose messages the test handles one by one.
    struct Setup {
        manager: IndexedDBManager,
        proxy_map: StorageProxyMap,
        origin: ImmutableOrigin,
        _storage_directory: DataDirectory,
    }

    const DATABASE: &str = "database";
    const STORE: &str = "books";

    impl Setup {
        fn new() -> Self {
            let storage_directory = DataDirectory::temporary_with_fallback(None);
            let handle: ClientStorageThreadHandle =
                ClientStorageThreadFactory::new(&storage_directory);
            let origin = ServoUrl::parse("https://example.com").unwrap().origin();
            let proxy_map = handle
                .obtain_a_storage_bottle_map(
                    StorageType::Local,
                    None,
                    StorageIdentifier::IndexedDB,
                    origin.clone(),
                )
                .recv()
                .unwrap()
                .unwrap();
            let (sender, port) = generic_channel::channel().unwrap();
            Self {
                manager: IndexedDBManager::new(port, sender, || None, true),
                proxy_map,
                origin,
                _storage_directory: storage_directory,
            }
        }

        fn key(&self) -> IndexedDBDescription {
            IndexedDBDescription {
                origin: self.origin.clone(),
                name: DATABASE.to_owned(),
            }
        }

        fn database(&mut self) -> &mut IndexedDBEnvironment<RedbEngine> {
            let key = self.key();
            self.manager.databases.get_mut(&key).unwrap()
        }

        fn sync(&mut self, operation: SyncOperation) {
            let _ = self
                .manager
                .handle_message(IndexedDBThreadMsg::Sync(operation));
        }

        /// Handle messages until the batches that run are done.
        fn settle(&mut self) {
            while self
                .manager
                .databases
                .values()
                .any(|db| db.running_readwrite.is_some() || !db.running_readonly.is_empty())
            {
                let message = self.manager.port.recv().unwrap();
                let _ = self.manager.handle_message(message);
            }
        }

        fn open(&mut self, version: Option<u64>) -> (Uuid, mpsc::Receiver<ConnectionMsg>) {
            let id = Uuid::new_v4();
            let (sender, receiver) = callback();
            self.sync(SyncOperation::OpenDatabase(
                sender,
                self.origin.clone(),
                DATABASE.to_owned(),
                version,
                id,
                self.proxy_map.clone(),
            ));
            (id, receiver)
        }

        fn schema(&mut self, txn: u64, store: &str) {
            let (callback, _) = callback();
            let _ = self
                .manager
                .handle_message(IndexedDBThreadMsg::AsyncSchemaOperation {
                    origin: self.origin.clone(),
                    database_name: DATABASE.to_owned(),
                    store_name: store.to_owned(),
                    operation: AsyncSchemaOperation::CreateObjectStore {
                        callback,
                        key_path: Some(KeyPath::String("id".to_owned())),
                        auto_increment: true,
                    },
                    transaction_serial_number: txn,
                });
        }

        /// Send a put of a value with the key `key`, which script generated.
        fn put(
            &mut self,
            txn: u64,
            mode: IndexedDBTxnMode,
            key: i64,
            retry: bool,
        ) -> mpsc::Receiver<BackendResult<PutItemResult>> {
            let (callback, receiver) = callback();
            let _ = self.manager.handle_message(IndexedDBThreadMsg::Async(
                self.origin.clone(),
                DATABASE.to_owned(),
                STORE.to_owned(),
                txn,
                0,
                mode,
                AsyncOperation::ReadWrite(AsyncReadWriteOperation::PutItem {
                    callback,
                    key: Some(IndexedDBKeyType::Number(key as f64)),
                    value: vec![key as u8],
                    should_overwrite: true,
                    key_is_generated: true,
                    retry,
                    index_keys: Vec::new(),
                }),
            ));
            receiver
        }

        fn transaction(&mut self) -> u64 {
            let (sender, receiver) = generic_channel::channel().unwrap();
            self.sync(SyncOperation::CreateTransaction {
                sender,
                origin: self.origin.clone(),
                db_name: DATABASE.to_owned(),
                mode: IndexedDBTxnMode::Readwrite,
                scope: vec![STORE.to_owned()],
            });
            receiver.recv().unwrap().unwrap()
        }

        fn commit(&mut self, txn: u64) -> mpsc::Receiver<TxnCompleteMsg> {
            let (callback, receiver) = callback();
            self.sync(SyncOperation::Commit(
                callback,
                self.origin.clone(),
                DATABASE.to_owned(),
                txn,
            ));
            receiver
        }

        fn finish(&mut self, txn: u64) {
            self.sync(SyncOperation::TransactionFinished {
                origin: self.origin.clone(),
                db_name: DATABASE.to_owned(),
                txn,
            });
        }

        /// Make the database, at version 1, with the store `STORE`.
        fn create(&mut self) {
            let (_, messages) = self.open(Some(1));
            let txn = upgrade_transaction(&messages);
            self.schema(txn, STORE);
            self.settle();
            assert!(self.commit(txn).recv().unwrap().result.is_ok());
            self.sync(SyncOperation::UpgradeTransactionFinished {
                origin: self.origin.clone(),
                db_name: DATABASE.to_owned(),
                txn,
                committed: true,
            });
            self.finish(txn);
            assert!(matches!(
                next_message(&messages),
                ConnectionMsg::Connection { version: 1, .. }
            ));
            // Only the connections of a test are open.
            self.manager.connections.clear();
        }
    }

    /// The next message about the connection itself.
    fn next_message(messages: &mpsc::Receiver<ConnectionMsg>) -> ConnectionMsg {
        loop {
            match messages.recv().unwrap() {
                ConnectionMsg::TxnMaybeCommit { .. } => {},
                message => return message,
            }
        }
    }

    fn upgrade_transaction(messages: &mpsc::Receiver<ConnectionMsg>) -> u64 {
        match next_message(messages) {
            ConnectionMsg::Upgrade { transaction, .. } => transaction,
            message => panic!("Expected an upgrade, got {message:?}"),
        }
    }

    #[test]
    fn closing_a_page_during_an_upgrade_undoes_the_batch_that_is_running() {
        let mut setup = Setup::new();
        setup.create();

        let (id, messages) = setup.open(Some(2));
        let txn = upgrade_transaction(&messages);
        // The first request runs, until its completion is handled, and the rest
        // are queued.
        setup.schema(txn, "x");
        for key in 1..20 {
            setup.put(txn, IndexedDBTxnMode::Versionchange, key, false);
        }
        assert!(setup.database().is_running(txn));
        setup.sync(SyncOperation::AbortPendingUpgrades {
            pending_upgrades: HashMap::from([(DATABASE.to_owned(), HashSet::from([id]))]),
            origin: setup.origin.clone(),
            proxy_map: setup.proxy_map.clone(),
        });
        // A page that opens the database meanwhile waits.
        let (_, reopened) = setup.open(None);
        assert!(reopened.try_recv().is_err());
        setup.settle();

        match next_message(&reopened) {
            ConnectionMsg::Connection {
                version,
                object_store_names,
                ..
            } => {
                assert_eq!(version, 1);
                assert_eq!(object_store_names, vec![STORE.to_owned()]);
            },
            message => panic!("Expected a connection, got {message:?}"),
        }
        assert_eq!(
            setup.database().key_generator_current_number(STORE),
            Some(1)
        );

        // The upgrade does not hold up later transactions.
        let txn = setup.transaction();
        let result = setup.put(txn, IndexedDBTxnMode::Readwrite, 1, false);
        setup.settle();
        assert!(matches!(result.recv().unwrap(), Ok(PutItemResult::Key(_))));
        assert!(setup.commit(txn).recv().unwrap().result.is_ok());
    }

    #[test]
    fn a_put_with_a_key_that_was_taken_since_is_repeated_before_the_next_ones() {
        let mut setup = Setup::new();
        setup.create();

        // Both transactions saw the key generator at 1.
        let first = setup.transaction();
        let second = setup.transaction();
        setup.put(first, IndexedDBTxnMode::Readwrite, 1, false);
        let stale = setup.put(second, IndexedDBTxnMode::Readwrite, 1, false);
        let next = setup.put(second, IndexedDBTxnMode::Readwrite, 2, false);
        setup.settle();
        assert!(setup.commit(first).recv().unwrap().result.is_ok());
        setup.finish(first);
        setup.settle();

        let Ok(PutItemResult::KeyGeneratorMoved { current_number, .. }) = stale.recv().unwrap()
        else {
            panic!("The key should have been taken.");
        };
        assert_eq!(current_number, 2);
        // The transaction can't go on, or commit, before the put is repeated.
        assert!(next.try_recv().is_err());
        assert!(!setup.database().can_commit_now(second));

        let repeated = setup.put(second, IndexedDBTxnMode::Readwrite, 2, true);
        setup.settle();
        assert_eq!(
            repeated.recv().unwrap().unwrap(),
            PutItemResult::Key(IndexedDBKeyType::Number(2.0))
        );
        let Ok(PutItemResult::KeyGeneratorMoved { current_number, .. }) = next.recv().unwrap()
        else {
            panic!("The key should have been taken.");
        };
        assert_eq!(current_number, 3);
        let repeated = setup.put(second, IndexedDBTxnMode::Readwrite, 3, true);
        setup.settle();
        assert!(matches!(
            repeated.recv().unwrap(),
            Ok(PutItemResult::Key(_))
        ));
        assert!(setup.commit(second).recv().unwrap().result.is_ok());
        assert_eq!(
            setup.database().key_generator_current_number(STORE),
            Some(4)
        );
    }

    #[test]
    fn aborting_a_transaction_does_not_lower_the_key_generator() {
        let mut setup = Setup::new();
        setup.create();

        // The second transaction is made while the generator is at 1.
        let first = setup.transaction();
        let second = setup.transaction();
        for key in 1..=3 {
            setup.put(first, IndexedDBTxnMode::Readwrite, key, false);
        }
        setup.settle();
        assert!(setup.commit(first).recv().unwrap().result.is_ok());
        setup.finish(first);

        setup.put(second, IndexedDBTxnMode::Readwrite, 4, false);
        setup.settle();
        let (callback, aborted) = callback();
        setup.sync(SyncOperation::Abort(
            callback,
            setup.origin.clone(),
            DATABASE.to_owned(),
            second,
        ));
        aborted.recv().unwrap();
        setup.finish(second);
        assert_eq!(
            setup.database().key_generator_current_number(STORE),
            Some(4)
        );
    }
}
