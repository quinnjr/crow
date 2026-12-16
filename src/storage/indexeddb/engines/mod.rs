/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;

use satellite_macros::MallocSizeOf;

pub use self::redb::{RedbEngine, delete_key};
use crate::malloc_size_of::MallocSizeOf;
use crate::storage_traits::indexeddb::{
    AsyncOperation, BackendError, CreateObjectResult, IndexedDBIndex, IndexedDBTxnMode, KeyPath,
};

mod encoding;
mod redb;

#[derive(MallocSizeOf)]
pub struct KvsOperation {
    pub store_name: String,
    pub operation: AsyncOperation,
}

#[derive(MallocSizeOf)]
pub struct KvsTransaction {
    // Mode could be used by a more optimal implementation of transactions
    // that has different allocated threadpools for reading and writing
    pub mode: IndexedDBTxnMode,
    pub requests: VecDeque<KvsOperation>,
}

pub trait KvsEngine: MallocSizeOf {
    type Error: std::error::Error + Into<BackendError>;

    fn create_store(
        &self,
        store_name: &str,
        key_path: Option<KeyPath>,
        auto_increment: bool,
    ) -> Result<CreateObjectResult, Self::Error>;

    fn delete_store(&self, store_name: &str) -> Result<(), Self::Error>;

    fn rename_store(&self, store_name: &str, new_name: &str) -> Result<(), Self::Error>;

    #[expect(dead_code)]
    fn close_store(&self, store_name: &str) -> Result<(), Self::Error>;

    /// Run a batch of the requests of transaction `serial_number`. The writes
    /// of a read/write transaction are only seen by that transaction until
    /// [`Self::commit_transaction`].
    ///
    /// `on_complete` is given the requests that were not run, if the batch
    /// stopped at a put that script has to repeat
    /// ([`PutItemResult::KeyGeneratorMoved`]). Script is told to only after
    /// `on_complete` returns.
    ///
    /// [`PutItemResult::KeyGeneratorMoved`]: crate::storage_traits::indexeddb::PutItemResult::KeyGeneratorMoved
    fn process_transaction(
        &self,
        serial_number: u64,
        transaction: KvsTransaction,
        on_complete: Box<dyn FnOnce(Option<VecDeque<KvsOperation>>) + Send + 'static>,
    );

    /// Write what transaction `serial_number` changed, all at once.
    fn commit_transaction(&self, serial_number: u64) -> Result<(), Self::Error>;

    /// Drop what transaction `serial_number` changed.
    fn abort_transaction(&self, serial_number: u64);

    /// Begin an upgrade transaction: what changes until
    /// [`Self::finish_upgrade`] is undone if it does not commit.
    fn begin_upgrade(&self) -> Result<(), Self::Error>;

    /// Finish the upgrade transaction, keeping its changes if it `committed`.
    /// After an error the engine must be dropped, which discards them, as does
    /// dropping it while an upgrade is under way.
    fn finish_upgrade(&self, committed: bool) -> Result<(), Self::Error>;

    fn key_generator_current_number(&self, store_name: &str) -> Option<i64>;
    fn set_key_generator_current_number(
        &self,
        store_name: &str,
        current_number: i64,
    ) -> Result<(), Self::Error>;
    fn key_path(&self, store_name: &str) -> Option<KeyPath>;
    fn object_store_names(&self) -> Result<Vec<String>, Self::Error>;
    fn object_store_ids(&self) -> Result<Vec<(i64, String)>, Self::Error>;
    fn indexes(&self, store_name: &str) -> Result<Vec<IndexedDBIndex>, Self::Error>;

    fn create_index(
        &self,
        store_name: &str,
        index_name: String,
        key_path: KeyPath,
        unique: bool,
        multi_entry: bool,
    ) -> Result<CreateObjectResult, Self::Error>;
    fn delete_index(&self, store_name: &str, index_name: String) -> Result<(), Self::Error>;

    fn version(&self) -> Result<u64, Self::Error>;
    fn set_version(&self, version: u64) -> Result<(), Self::Error>;
}
