/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use keyring_core::{CredentialStore, mock};
use serde::{Deserialize, Serialize};

use super::{RedbEngine, STORE_FILE};
use crate::base::generic_channel::{self, GenericReceiver};
use crate::base::threadpool::ThreadPool;
use crate::profile_traits::generic_callback::GenericCallback;
use crate::storage::indexeddb::engines::{KvsEngine, KvsOperation, KvsTransaction};
use crate::storage_traits::indexeddb::{
    AsyncOperation, AsyncReadOnlyOperation, AsyncReadWriteOperation, AsyncSchemaOperation,
    BackendError, BackendResult, CreateObjectResult, IndexBackfill, IndexKeys, IndexedDBKeyRange,
    IndexedDBKeyType, IndexedDBRecord, IndexedDBTxnMode, KeyPath, PopulateIndexResult,
    PutItemResult, RecordIndexKeys,
};

const STORE: &str = "store";

struct Setup {
    _root: tempfile::TempDir,
    path: PathBuf,
    keyring: Arc<CredentialStore>,
}

fn setup() -> Setup {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("client-storage-v1/bottles/a/database");
    Setup {
        _root: root,
        path,
        keyring: mock::Store::new().unwrap(),
    }
}

fn open(setup: &Setup) -> RedbEngine {
    RedbEngine::new(
        Some(setup.keyring.clone()),
        setup.path.clone(),
        false,
        false,
        ThreadPool::global(),
    )
    .unwrap()
}

fn channel<T>() -> (GenericCallback<T>, GenericReceiver<T>)
where
    T: for<'de> Deserialize<'de> + Serialize + Send + Sync + 'static,
{
    let (sender, receiver) = generic_channel::channel().unwrap();
    let callback = GenericCallback::new(move |result| {
        let _ = sender.send(result.unwrap());
    })
    .unwrap();
    (callback, receiver)
}

/// Run `operations` against `STORE` as transaction `serial` in `mode`, and wait
/// until they are done. Returns the operations left if it stopped at a put to
/// repeat.
fn run(
    engine: &RedbEngine,
    serial: u64,
    mode: IndexedDBTxnMode,
    operations: Vec<AsyncOperation>,
) -> Option<VecDeque<KvsOperation>> {
    let (done_sender, done) = std::sync::mpsc::channel();
    engine.process_transaction(
        serial,
        KvsTransaction {
            mode,
            requests: operations
                .into_iter()
                .map(|operation| KvsOperation {
                    store_name: STORE.to_owned(),
                    operation,
                })
                .collect::<VecDeque<_>>(),
        },
        Box::new(move |stopped| {
            let _ = done_sender.send(stopped);
        }),
    );
    done.recv().unwrap()
}

fn number(value: f64) -> IndexedDBKeyType {
    IndexedDBKeyType::Number(value)
}

fn string(value: &str) -> IndexedDBKeyType {
    IndexedDBKeyType::String(value.to_owned())
}

fn put_with_indexes(
    engine: &RedbEngine,
    serial: u64,
    key: IndexedDBKeyType,
    value: &[u8],
    index_keys: Vec<IndexKeys>,
) -> BackendResult<PutItemResult> {
    put_in(
        engine,
        serial,
        IndexedDBTxnMode::Readwrite,
        key,
        value,
        index_keys,
    )
}

fn put_in(
    engine: &RedbEngine,
    serial: u64,
    mode: IndexedDBTxnMode,
    key: IndexedDBKeyType,
    value: &[u8],
    index_keys: Vec<IndexKeys>,
) -> BackendResult<PutItemResult> {
    let (callback, result) = channel();
    run(
        engine,
        serial,
        mode,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::PutItem {
                callback,
                key: Some(key),
                value: value.to_vec(),
                should_overwrite: true,
                key_is_generated: false,
                retry: false,
                index_keys,
            },
        )],
    );
    result.recv().unwrap()
}

fn put(engine: &RedbEngine, serial: u64, key: IndexedDBKeyType, value: &[u8]) {
    put_with_indexes(engine, serial, key, value, Vec::new()).unwrap();
}

fn iterate(
    engine: &RedbEngine,
    serial: u64,
    mode: IndexedDBTxnMode,
    range: IndexedDBKeyRange,
    index_name: Option<&str>,
) -> Vec<IndexedDBRecord> {
    let (callback, result) = channel();
    run(
        engine,
        serial,
        mode,
        vec![AsyncOperation::ReadOnly(AsyncReadOnlyOperation::Iterate {
            callback,
            key_range: range,
            index_name: index_name.map(str::to_owned),
        })],
    );
    result.recv().unwrap().unwrap()
}

fn keys(records: &[IndexedDBRecord]) -> Vec<IndexedDBKeyType> {
    records.iter().map(|record| record.key.clone()).collect()
}

fn all(engine: &RedbEngine) -> Vec<IndexedDBRecord> {
    iterate(
        engine,
        u64::MAX,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::default(),
        None,
    )
}

fn with_store(setup: &Setup) -> RedbEngine {
    let engine = open(setup);
    assert_eq!(
        engine.create_store(STORE, None, false).unwrap(),
        CreateObjectResult::Created
    );
    engine
}

#[test]
fn records_come_back_in_key_order_within_ranges() {
    let setup = setup();
    let engine = with_store(&setup);
    let keys_in_order = vec![
        number(-5.0),
        number(1.0),
        number(2.5),
        number(10.0),
        IndexedDBKeyType::Date(0.0),
        string(""),
        string("a"),
        string("ab"),
        string("b"),
        IndexedDBKeyType::Binary(vec![0, 1]),
        IndexedDBKeyType::Array(vec![number(1.0)]),
    ];
    // Store them out of order, in one transaction.
    for (serial, key) in keys_in_order.iter().rev().enumerate() {
        put(&engine, 1, key.clone(), &[serial as u8]);
    }
    assert!(engine.commit_transaction(1).is_ok());

    assert_eq!(keys(&all(&engine)), keys_in_order);
    let range = IndexedDBKeyRange::new(Some(number(1.0)), Some(string("ab")), true, false);
    assert_eq!(
        keys(&iterate(
            &engine,
            2,
            IndexedDBTxnMode::Readonly,
            range,
            None
        )),
        vec![
            number(2.5),
            number(10.0),
            IndexedDBKeyType::Date(0.0),
            string(""),
            string("a"),
            string("ab"),
        ]
    );

    let (callback, result) = channel();
    let (count_callback, count) = channel();
    let (key_callback, first_key) = channel();
    run(
        &engine,
        3,
        IndexedDBTxnMode::Readonly,
        vec![
            AsyncOperation::ReadOnly(AsyncReadOnlyOperation::GetAllKeys {
                callback,
                key_range: IndexedDBKeyRange::lower_bound(string(""), false),
                count: Some(2),
            }),
            AsyncOperation::ReadOnly(AsyncReadOnlyOperation::Count {
                callback: count_callback,
                key_range: IndexedDBKeyRange::upper_bound(number(10.0), true),
            }),
            AsyncOperation::ReadOnly(AsyncReadOnlyOperation::GetKey {
                callback: key_callback,
                key_range: IndexedDBKeyRange::lower_bound(number(2.0), false),
            }),
        ],
    );
    assert_eq!(
        result.recv().unwrap().unwrap(),
        vec![string(""), string("a")]
    );
    assert_eq!(count.recv().unwrap().unwrap(), 3);
    assert_eq!(first_key.recv().unwrap().unwrap(), Some(number(2.5)));
}

#[test]
fn removing_a_range_respects_open_bounds() {
    let setup = setup();
    let engine = with_store(&setup);
    for key in 1..=6 {
        put(&engine, 1, number(key as f64), &[key]);
    }
    let (callback, result) = channel();
    run(
        &engine,
        1,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::RemoveItem {
                callback,
                key_range: IndexedDBKeyRange::new(
                    Some(number(2.0)),
                    Some(number(5.0)),
                    true,
                    false,
                ),
            },
        )],
    );
    result.recv().unwrap().unwrap();
    engine.commit_transaction(1).unwrap();
    assert_eq!(
        keys(&all(&engine)),
        vec![number(1.0), number(2.0), number(6.0)]
    );
}

#[test]
fn an_aborted_transaction_leaves_nothing_behind() {
    let setup = setup();
    let engine = with_store(&setup);
    put(&engine, 1, number(1.0), b"kept");
    engine.commit_transaction(1).unwrap();

    put(&engine, 2, number(2.0), b"dropped");
    put(&engine, 2, number(1.0), b"overwritten");
    // The transaction sees its own writes; others don't until it commits.
    let own = iterate(
        &engine,
        2,
        IndexedDBTxnMode::Readwrite,
        IndexedDBKeyRange::default(),
        None,
    );
    assert_eq!(keys(&own), vec![number(1.0), number(2.0)]);
    assert_eq!(own[0].value, b"overwritten");
    assert_eq!(keys(&all(&engine)), vec![number(1.0)]);

    engine.abort_transaction(2);
    // Committing after an abort writes nothing.
    engine.commit_transaction(2).unwrap();
    let records = all(&engine);
    assert_eq!(keys(&records), vec![number(1.0)]);
    assert_eq!(records[0].value, b"kept");
}

#[test]
fn a_transaction_commits_all_its_writes_at_once() {
    let setup = setup();
    let engine = with_store(&setup);
    put(&engine, 1, number(1.0), b"one");
    put(&engine, 1, number(2.0), b"two");
    assert!(all(&engine).is_empty());
    engine.commit_transaction(1).unwrap();
    assert_eq!(keys(&all(&engine)), vec![number(1.0), number(2.0)]);
}

#[test]
fn putting_without_overwrite_keeps_the_existing_record() {
    let setup = setup();
    let engine = with_store(&setup);
    put(&engine, 1, number(1.0), b"first");
    let (callback, result) = channel();
    run(
        &engine,
        1,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::PutItem {
                callback,
                key: Some(number(1.0)),
                value: b"second".to_vec(),
                should_overwrite: false,
                key_is_generated: false,
                retry: false,
                index_keys: Vec::new(),
            },
        )],
    );
    assert_eq!(
        result.recv().unwrap().unwrap(),
        PutItemResult::CannotOverwrite
    );
    engine.commit_transaction(1).unwrap();
    assert_eq!(all(&engine)[0].value, b"first");
}

#[test]
fn generated_keys_advance_the_key_generator() {
    let setup = setup();
    let engine = open(&setup);
    engine.create_store(STORE, None, true).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(1));
    let (first, first_result) = channel();
    let (second, second_result) = channel();
    let put = |callback| {
        AsyncOperation::ReadWrite(AsyncReadWriteOperation::PutItem {
            callback,
            key: None,
            value: b"value".to_vec(),
            should_overwrite: false,
            key_is_generated: false,
            retry: false,
            index_keys: Vec::new(),
        })
    };
    run(
        &engine,
        1,
        IndexedDBTxnMode::Readwrite,
        vec![put(first), put(second)],
    );
    assert_eq!(
        first_result.recv().unwrap().unwrap(),
        PutItemResult::Key(number(1.0))
    );
    assert_eq!(
        second_result.recv().unwrap().unwrap(),
        PutItemResult::Key(number(2.0))
    );
    engine.commit_transaction(1).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(3));
    engine.set_key_generator_current_number(STORE, 1).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(1));
}

fn index_keys(name: &str, keys: Vec<IndexedDBKeyType>) -> Vec<IndexKeys> {
    vec![IndexKeys {
        index_name: name.to_owned(),
        keys,
    }]
}

fn with_index(setup: &Setup, unique: bool, multi_entry: bool) -> RedbEngine {
    let engine = with_store(setup);
    assert_eq!(
        engine
            .create_index(
                STORE,
                "by_name".to_owned(),
                KeyPath::String("name".to_owned()),
                unique,
                multi_entry,
            )
            .unwrap(),
        CreateObjectResult::Created
    );
    engine
}

#[test]
fn an_index_orders_records_by_index_key_then_primary_key() {
    let setup = setup();
    let engine = with_index(&setup, false, false);
    put_with_indexes(
        &engine,
        1,
        number(3.0),
        b"c",
        index_keys("by_name", vec![string("bob")]),
    )
    .unwrap();
    put_with_indexes(
        &engine,
        1,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("bob")]),
    )
    .unwrap();
    put_with_indexes(
        &engine,
        1,
        number(2.0),
        b"b",
        index_keys("by_name", vec![string("al")]),
    )
    .unwrap();
    // A record without an index key is not in the index.
    put(&engine, 1, number(4.0), b"d");
    engine.commit_transaction(1).unwrap();

    let records = iterate(
        &engine,
        2,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::default(),
        Some("by_name"),
    );
    let found: Vec<_> = records
        .iter()
        .map(|record| {
            (
                record.key.clone(),
                record.primary_key.clone(),
                record.value.clone(),
            )
        })
        .collect();
    assert_eq!(
        found,
        vec![
            (string("al"), number(2.0), b"b".to_vec()),
            (string("bob"), number(1.0), b"a".to_vec()),
            (string("bob"), number(3.0), b"c".to_vec()),
        ]
    );
    let bobs = iterate(
        &engine,
        3,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::only(string("bob")),
        Some("by_name"),
    );
    assert_eq!(bobs.len(), 2);
    let after_al = iterate(
        &engine,
        3,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::lower_bound(string("al"), true),
        Some("by_name"),
    );
    assert_eq!(keys(&after_al), vec![string("bob"), string("bob")]);
}

#[test]
fn index_entries_follow_their_records() {
    let setup = setup();
    let engine = with_index(&setup, false, true);
    // A multi-entry index gets an entry for each key.
    put_with_indexes(
        &engine,
        1,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("x"), string("y"), string("x")]),
    )
    .unwrap();
    put_with_indexes(
        &engine,
        1,
        number(2.0),
        b"b",
        index_keys("by_name", vec![string("y")]),
    )
    .unwrap();
    engine.commit_transaction(1).unwrap();
    let by_name = |serial| {
        iterate(
            &engine,
            serial,
            IndexedDBTxnMode::Readonly,
            IndexedDBKeyRange::default(),
            Some("by_name"),
        )
        .into_iter()
        .map(|record| (record.key, record.primary_key))
        .collect::<Vec<_>>()
    };
    assert_eq!(
        by_name(2),
        vec![
            (string("x"), number(1.0)),
            (string("y"), number(1.0)),
            (string("y"), number(2.0)),
        ]
    );

    // Replacing a record replaces its entries.
    put_with_indexes(
        &engine,
        3,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("z")]),
    )
    .unwrap();
    engine.commit_transaction(3).unwrap();
    assert_eq!(
        by_name(4),
        vec![(string("y"), number(2.0)), (string("z"), number(1.0))]
    );

    // Removing a record removes its entries.
    let (callback, result) = channel();
    run(
        &engine,
        5,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::RemoveItem {
                callback,
                key_range: IndexedDBKeyRange::only(number(2.0)),
            },
        )],
    );
    result.recv().unwrap().unwrap();
    engine.commit_transaction(5).unwrap();
    assert_eq!(by_name(6), vec![(string("z"), number(1.0))]);

    // Clearing the store empties the index.
    let (callback, result) = channel();
    run(
        &engine,
        7,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(AsyncReadWriteOperation::Clear(
            callback,
        ))],
    );
    result.recv().unwrap().unwrap();
    engine.commit_transaction(7).unwrap();
    assert!(by_name(8).is_empty());
}

#[test]
fn a_unique_index_rejects_a_second_record_with_its_key() {
    let setup = setup();
    let engine = with_index(&setup, true, false);
    put_with_indexes(
        &engine,
        1,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("x")]),
    )
    .unwrap();
    assert_eq!(
        put_with_indexes(
            &engine,
            1,
            number(2.0),
            b"b",
            index_keys("by_name", vec![string("x")])
        )
        .unwrap(),
        PutItemResult::CannotOverwrite
    );
    // The same record may keep its key.
    assert_eq!(
        put_with_indexes(
            &engine,
            1,
            number(1.0),
            b"c",
            index_keys("by_name", vec![string("x")])
        )
        .unwrap(),
        PutItemResult::Key(number(1.0))
    );
    engine.commit_transaction(1).unwrap();
    let records = all(&engine);
    assert_eq!(keys(&records), vec![number(1.0)]);
    assert_eq!(records[0].value, b"c");
}

#[test]
fn indexes_can_be_listed_renamed_and_deleted() {
    let setup = setup();
    let engine = with_index(&setup, true, false);
    put_with_indexes(
        &engine,
        1,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("x")]),
    )
    .unwrap();
    engine.commit_transaction(1).unwrap();
    let indexes = engine.indexes(STORE).unwrap();
    assert_eq!(indexes.len(), 1);
    assert_eq!(indexes[0].name, "by_name");
    assert!(indexes[0].unique);

    let (callback, _errors) = channel::<BackendError>();
    run(
        &engine,
        2,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::Schema(AsyncSchemaOperation::RenameIndex {
            callback,
            index_name: "by_name".to_owned(),
            new_name: "by_label".to_owned(),
        })],
    );
    assert_eq!(engine.indexes(STORE).unwrap()[0].name, "by_label");
    assert_eq!(
        iterate(
            &engine,
            3,
            IndexedDBTxnMode::Readonly,
            IndexedDBKeyRange::default(),
            Some("by_label"),
        )
        .len(),
        1
    );

    engine.delete_index(STORE, "by_label".to_owned()).unwrap();
    assert!(engine.indexes(STORE).unwrap().is_empty());
    // A new index with the old name has no entries.
    engine
        .create_index(
            STORE,
            "by_label".to_owned(),
            KeyPath::String("name".to_owned()),
            false,
            false,
        )
        .unwrap();
    assert!(
        iterate(
            &engine,
            4,
            IndexedDBTxnMode::Readonly,
            IndexedDBKeyRange::default(),
            Some("by_label"),
        )
        .is_empty()
    );
}

#[test]
fn deleting_a_store_removes_its_records() {
    let setup = setup();
    let engine = with_index(&setup, false, false);
    put_with_indexes(
        &engine,
        1,
        number(1.0),
        b"a",
        index_keys("by_name", vec![string("x")]),
    )
    .unwrap();
    engine.commit_transaction(1).unwrap();
    engine.delete_store(STORE).unwrap();
    assert!(engine.delete_store(STORE).is_err());
    assert!(engine.object_store_names().unwrap().is_empty());
    engine.create_store(STORE, None, false).unwrap();
    assert!(all(&engine).is_empty());
}

#[test]
fn everything_lasts_across_sessions() {
    let setup = setup();
    {
        let engine = with_index(&setup, true, false);
        engine
            .create_store("other", Some(KeyPath::String("id".to_owned())), true)
            .unwrap();
        engine.set_version(7).unwrap();
        put_with_indexes(
            &engine,
            1,
            number(1.0),
            b"a",
            index_keys("by_name", vec![string("x")]),
        )
        .unwrap();
        engine.commit_transaction(1).unwrap();
        // Uncommitted writes are lost with the session.
        put(&engine, 2, number(2.0), b"b");
    }
    let engine = open(&setup);
    assert!(!engine.created_db_path());
    assert_eq!(engine.version().unwrap(), 7);
    let mut names = engine.object_store_names().unwrap();
    names.sort();
    assert_eq!(names, vec!["other".to_owned(), STORE.to_owned()]);
    assert_eq!(
        engine.key_path("other"),
        Some(KeyPath::String("id".to_owned()))
    );
    assert_eq!(engine.key_generator_current_number("other"), Some(1));
    assert_eq!(engine.key_generator_current_number(STORE), None);
    assert_eq!(keys(&all(&engine)), vec![number(1.0)]);
    assert_eq!(
        iterate(
            &engine,
            3,
            IndexedDBTxnMode::Readonly,
            IndexedDBKeyRange::default(),
            Some("by_name"),
        )
        .len(),
        1
    );
}

#[test]
fn a_new_database_has_version_zero_and_no_stores() {
    let setup = setup();
    let engine = open(&setup);
    assert!(engine.created_db_path());
    assert_eq!(engine.version().unwrap(), 0);
    assert!(engine.object_store_names().unwrap().is_empty());
}

#[test]
fn nothing_is_readable_on_disk() {
    let setup = setup();
    let marker = b"a value that must never reach the disk in the clear";
    {
        let engine = with_index(&setup, false, false);
        put_with_indexes(
            &engine,
            1,
            string("a key that must stay secret"),
            marker,
            index_keys(
                "by_name",
                vec![string("an index key that must stay secret")],
            ),
        )
        .unwrap();
        engine.commit_transaction(1).unwrap();
    }
    let raw = std::fs::read(setup.path.join(STORE_FILE)).unwrap();
    for secret in [
        &marker[..],
        b"must stay secret",
        b"by_name",
        STORE.as_bytes(),
    ] {
        assert!(
            !raw.windows(secret.len()).any(|window| window == secret),
            "{:?} is on disk",
            String::from_utf8_lossy(secret)
        );
    }
}

fn store_with_a_record(setup: &Setup) {
    let engine = with_store(setup);
    engine.set_version(3).unwrap();
    put(&engine, 1, number(1.0), b"a");
    engine.commit_transaction(1).unwrap();
}

fn assert_started_over(engine: &RedbEngine) {
    assert!(engine.created_db_path());
    assert_eq!(engine.version().unwrap(), 0);
    assert!(engine.object_store_names().unwrap().is_empty());
}

/// The files in `directory` that were set aside as unreadable.
fn set_aside(directory: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(&format!("{STORE_FILE}.unreadable-")))
        .collect()
}

#[test]
fn a_corrupt_database_starts_over() {
    let setup = setup();
    store_with_a_record(&setup);
    let file = setup.path.join(STORE_FILE);
    let mut raw = std::fs::read(&file).unwrap();
    for byte in &mut raw[16..] {
        *byte ^= 0x5a;
    }
    std::fs::write(&file, raw).unwrap();
    assert_started_over(&open(&setup));
    // What was there is kept aside, not deleted.
    assert_eq!(set_aside(&setup.path).len(), 1);
}

#[test]
fn a_database_whose_key_is_gone_starts_over() {
    let setup = setup();
    store_with_a_record(&setup);
    let key_directory = setup.path.join("../../../indexeddb-key");
    std::fs::remove_file(key_directory.join("key.pq")).unwrap();
    super::key::forget_opened_keys();
    assert_started_over(&open(&setup));
    assert_eq!(set_aside(&setup.path).len(), 1);
}

#[test]
fn temporary_storage_needs_no_keyring() {
    let setup = setup();
    let engine =
        RedbEngine::new(None, setup.path.clone(), true, true, ThreadPool::global()).unwrap();
    engine.create_store(STORE, None, false).unwrap();
    assert_eq!(engine.object_store_names().unwrap(), vec![STORE.to_owned()]);
}

#[test]
fn there_is_no_database_without_a_keyring() {
    let setup = setup();
    let error = RedbEngine::new(None, setup.path.clone(), true, false, ThreadPool::global())
        .err()
        .unwrap();
    assert!(matches!(error, super::RedbEngineError::Key(_)));
    assert!(!setup.path.join(STORE_FILE).exists());
}

#[test]
fn an_open_database_is_not_opened_twice() {
    let setup = setup();
    let _engine = open(&setup);
    let error = RedbEngine::new(
        Some(setup.keyring.clone()),
        setup.path.clone(),
        false,
        false,
        ThreadPool::global(),
    )
    .err()
    .unwrap();
    assert!(matches!(
        error,
        super::RedbEngineError::Database(redb::Error::DatabaseAlreadyOpen)
    ));
}

fn upgrade_with_changes(engine: &RedbEngine) {
    engine.begin_upgrade().unwrap();
    engine.set_version(2).unwrap();
    let (callback, _errors) = channel::<BackendError>();
    run(
        engine,
        9,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::Schema(
            AsyncSchemaOperation::DeleteObjectStore { callback },
        )],
    );
    engine.create_store("new", None, false).unwrap();
}

#[test]
fn an_aborted_upgrade_restores_the_schema_and_the_data() {
    let setup = setup();
    let engine = with_store(&setup);
    engine.set_version(1).unwrap();
    put(&engine, 1, number(1.0), b"a");
    engine.commit_transaction(1).unwrap();

    upgrade_with_changes(&engine);
    assert_eq!(engine.object_store_names().unwrap(), vec!["new".to_owned()]);
    engine.finish_upgrade(false).unwrap();

    assert_eq!(engine.version().unwrap(), 1);
    assert_eq!(engine.object_store_names().unwrap(), vec![STORE.to_owned()]);
    assert_eq!(keys(&all(&engine)), vec![number(1.0)]);
}

#[test]
fn a_committed_upgrade_lasts() {
    let setup = setup();
    {
        let engine = with_store(&setup);
        engine.set_version(1).unwrap();
        upgrade_with_changes(&engine);
        engine.finish_upgrade(true).unwrap();
    }
    let engine = open(&setup);
    assert_eq!(engine.version().unwrap(), 2);
    assert_eq!(engine.object_store_names().unwrap(), vec!["new".to_owned()]);
}

#[test]
fn a_database_moved_to_another_directory_starts_over() {
    let setup = setup();
    store_with_a_record(&setup);
    let moved = setup.path.with_file_name("moved");
    std::fs::create_dir_all(&moved).unwrap();
    std::fs::rename(setup.path.join(STORE_FILE), moved.join(STORE_FILE)).unwrap();
    let engine = RedbEngine::new(
        Some(setup.keyring.clone()),
        moved,
        false,
        false,
        ThreadPool::global(),
    )
    .unwrap();
    assert_started_over(&engine);
}

#[test]
fn the_key_generator_advances_only_when_its_transaction_commits() {
    let setup = setup();
    let engine = open(&setup);
    engine.create_store(STORE, None, true).unwrap();
    let generated = |serial| {
        let (callback, result) = channel();
        run(
            &engine,
            serial,
            IndexedDBTxnMode::Readwrite,
            vec![AsyncOperation::ReadWrite(
                AsyncReadWriteOperation::PutItem {
                    callback,
                    key: None,
                    value: b"value".to_vec(),
                    should_overwrite: false,
                    key_is_generated: false,
                    retry: false,
                    index_keys: Vec::new(),
                },
            )],
        );
        result.recv().unwrap().unwrap()
    };
    assert_eq!(generated(1), PutItemResult::Key(number(1.0)));
    // The transaction sees its own key generator, and nothing else does yet.
    assert_eq!(generated(1), PutItemResult::Key(number(2.0)));
    assert_eq!(engine.key_generator_current_number(STORE), Some(1));
    engine.abort_transaction(1);
    assert_eq!(engine.key_generator_current_number(STORE), Some(1));

    assert_eq!(generated(2), PutItemResult::Key(number(1.0)));
    engine.commit_transaction(2).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(2));
}

const UPGRADE: u64 = 9;

fn create_index_in_upgrade(engine: &RedbEngine, name: &str, unique: bool) {
    let (callback, _errors) = channel::<BackendError>();
    run(
        engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::Schema(AsyncSchemaOperation::CreateIndex {
            callback,
            index_name: name.to_owned(),
            key_path: KeyPath::String("name".to_owned()),
            unique,
            multi_entry: false,
        })],
    );
}

fn backfill(engine: &RedbEngine, name: &str) -> IndexBackfill {
    let (callback, result) = channel();
    run(
        engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::Schema(
            AsyncSchemaOperation::IndexBackfill {
                callback,
                index_name: name.to_owned(),
            },
        )],
    );
    result.recv().unwrap().unwrap()
}

fn populate(
    engine: &RedbEngine,
    index: u64,
    records: Vec<(f64, &str)>,
) -> BackendResult<PopulateIndexResult> {
    let (callback, result) = channel();
    run(
        engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::Schema(
            AsyncSchemaOperation::PopulateIndex {
                callback,
                index,
                records: records
                    .into_iter()
                    .map(|(primary_key, key)| RecordIndexKeys {
                        primary_key: number(primary_key),
                        keys: vec![string(key)],
                    })
                    .collect(),
            },
        )],
    );
    result.recv().unwrap()
}

fn store_with_records(setup: &Setup, count: u8) -> RedbEngine {
    let engine = with_store(setup);
    for key in 1..=count {
        put(&engine, 1, number(key as f64), &[key]);
    }
    engine.commit_transaction(1).unwrap();
    engine
}

#[test]
fn a_new_index_is_filled_in_for_the_records_already_stored() {
    let setup = setup();
    let engine = store_with_records(&setup, 3);
    engine.begin_upgrade().unwrap();
    create_index_in_upgrade(&engine, "by_name", false);
    let backfill = backfill(&engine, "by_name");
    assert_eq!(
        backfill.records,
        vec![
            (number(1.0), vec![1]),
            (number(2.0), vec![2]),
            (number(3.0), vec![3]),
        ]
    );

    // Records written after the index was made already have their keys in it.
    put_in(
        &engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        number(2.0),
        b"new",
        index_keys("by_name", vec![string("z")]),
    )
    .unwrap();
    let (callback, removed) = channel();
    run(
        &engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::RemoveItem {
                callback,
                key_range: IndexedDBKeyRange::only(number(3.0)),
            },
        )],
    );
    removed.recv().unwrap().unwrap();

    assert_eq!(
        populate(
            &engine,
            backfill.index,
            vec![(1.0, "b"), (2.0, "stale"), (3.0, "a")]
        )
        .unwrap(),
        PopulateIndexResult::Populated
    );
    engine.finish_upgrade(true).unwrap();

    let records = iterate(
        &engine,
        10,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::default(),
        Some("by_name"),
    );
    assert_eq!(keys(&records), vec![string("b"), string("z")]);
    let primary_keys: Vec<_> = records
        .iter()
        .map(|record| record.primary_key.clone())
        .collect();
    assert_eq!(primary_keys, vec![number(1.0), number(2.0)]);

    // Removing a filled in record removes its index entry.
    let (callback, removed) = channel();
    run(
        &engine,
        11,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::RemoveItem {
                callback,
                key_range: IndexedDBKeyRange::only(number(1.0)),
            },
        )],
    );
    removed.recv().unwrap().unwrap();
    engine.commit_transaction(11).unwrap();
    let records = iterate(
        &engine,
        12,
        IndexedDBTxnMode::Readonly,
        IndexedDBKeyRange::default(),
        Some("by_name"),
    );
    assert_eq!(keys(&records), vec![string("z")]);
}

#[test]
fn a_unique_index_that_the_stored_records_break_is_not_filled_in() {
    let setup = setup();
    let engine = store_with_records(&setup, 2);
    engine.begin_upgrade().unwrap();
    create_index_in_upgrade(&engine, "by_name", true);
    let backfill = backfill(&engine, "by_name");
    assert_eq!(
        populate(&engine, backfill.index, vec![(1.0, "same"), (2.0, "same")]).unwrap(),
        PopulateIndexResult::ConstraintViolated
    );
    let records = iterate(
        &engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        IndexedDBKeyRange::default(),
        Some("by_name"),
    );
    assert!(records.is_empty());
}

#[test]
fn a_unique_index_is_checked_against_records_written_since_it_was_made() {
    let setup = setup();
    let engine = store_with_records(&setup, 1);
    engine.begin_upgrade().unwrap();
    create_index_in_upgrade(&engine, "by_name", true);
    let backfill = backfill(&engine, "by_name");
    put_in(
        &engine,
        UPGRADE,
        IndexedDBTxnMode::Versionchange,
        number(5.0),
        b"new",
        index_keys("by_name", vec![string("taken")]),
    )
    .unwrap();
    assert_eq!(
        populate(&engine, backfill.index, vec![(1.0, "taken")]).unwrap(),
        PopulateIndexResult::ConstraintViolated
    );
}

#[test]
fn an_index_on_an_empty_store_has_nothing_to_fill_in() {
    let setup = setup();
    let engine = with_store(&setup);
    engine.begin_upgrade().unwrap();
    create_index_in_upgrade(&engine, "by_name", false);
    assert!(backfill(&engine, "by_name").records.is_empty());
}

/// A put whose key, `number`, script generated and put in the value.
fn generated_put(
    key: f64,
    value: &[u8],
) -> (
    AsyncOperation,
    GenericReceiver<BackendResult<PutItemResult>>,
) {
    let (callback, result) = channel();
    let operation = AsyncOperation::ReadWrite(AsyncReadWriteOperation::PutItem {
        callback,
        key: Some(number(key)),
        value: value.to_vec(),
        should_overwrite: true,
        key_is_generated: true,
        retry: false,
        index_keys: Vec::new(),
    });
    (operation, result)
}

#[test]
fn overlapping_transactions_do_not_reuse_a_generated_key() {
    let setup = setup();
    let engine = open(&setup);
    engine
        .create_store(STORE, Some(KeyPath::String("id".to_owned())), true)
        .unwrap();
    // Both transactions generated their keys before either ran.
    let (first, first_result) = generated_put(1.0, b"first");
    assert!(run(&engine, 1, IndexedDBTxnMode::Readwrite, vec![first]).is_none());
    assert_eq!(
        first_result.recv().unwrap().unwrap(),
        PutItemResult::Key(number(1.0))
    );
    engine.commit_transaction(1).unwrap();

    let (second, second_result) = generated_put(1.0, b"second");
    let (third, _third_result) = generated_put(2.0, b"third");
    let left = run(&engine, 2, IndexedDBTxnMode::Readwrite, vec![second, third]);
    // What follows the put waits until it is repeated.
    assert_eq!(left.map(|left| left.len()), Some(1));
    assert_eq!(
        second_result.recv().unwrap().unwrap(),
        PutItemResult::KeyGeneratorMoved {
            current_number: 2,
            value: b"second".to_vec(),
            should_overwrite: true,
        }
    );
    let (again, again_result) = generated_put(2.0, b"second");
    assert!(run(&engine, 2, IndexedDBTxnMode::Readwrite, vec![again]).is_none());
    assert_eq!(
        again_result.recv().unwrap().unwrap(),
        PutItemResult::Key(number(2.0))
    );
    engine.commit_transaction(2).unwrap();

    let records = all(&engine);
    assert_eq!(keys(&records), vec![number(1.0), number(2.0)]);
    assert_eq!(records[0].value, b"first");
    assert_eq!(engine.key_generator_current_number(STORE), Some(3));
}

#[test]
fn a_commit_never_lowers_the_key_generator() {
    let setup = setup();
    let engine = open(&setup);
    engine.create_store(STORE, None, true).unwrap();
    // Two transactions that ran before either committed.
    put(&engine, 1, number(3.0), b"behind");
    put(&engine, 2, number(9.0), b"ahead");
    engine.commit_transaction(2).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(10));
    engine.commit_transaction(1).unwrap();
    assert_eq!(engine.key_generator_current_number(STORE), Some(10));
}

#[test]
fn explicit_keys_move_the_key_generator_up_to_its_end() {
    let setup = setup();
    let engine = open(&setup);
    engine.create_store(STORE, None, true).unwrap();
    for (key, current) in [
        (number(5.5), 6),
        (number(2.0), 6),
        (string("a"), 6),
        (number(f64::INFINITY), (1 << 53) + 1),
    ] {
        put(&engine, 1, key, b"value");
        engine.commit_transaction(1).unwrap();
        assert_eq!(engine.key_generator_current_number(STORE), Some(current));
    }
    // It has no more keys to give.
    let (callback, result) = channel();
    run(
        &engine,
        2,
        IndexedDBTxnMode::Readwrite,
        vec![AsyncOperation::ReadWrite(
            AsyncReadWriteOperation::PutItem {
                callback,
                key: None,
                value: b"value".to_vec(),
                should_overwrite: false,
                key_is_generated: true,
                retry: false,
                index_keys: Vec::new(),
            },
        )],
    );
    assert_eq!(
        result.recv().unwrap().unwrap(),
        PutItemResult::CannotOverwrite
    );
}

/// A database at version 1 with one record in `STORE`.
fn store_at_version_one(setup: &Setup) -> RedbEngine {
    let engine = with_store(setup);
    engine.set_version(1).unwrap();
    put(&engine, 1, number(1.0), b"before");
    engine.commit_transaction(1).unwrap();
    engine
}

fn upgrade_partly(engine: &RedbEngine) {
    engine.set_version(2).unwrap();
    engine.create_store("x", None, false).unwrap();
    put_in(
        engine,
        2,
        IndexedDBTxnMode::Versionchange,
        number(2.0),
        b"during",
        Vec::new(),
    )
    .unwrap();
}

fn assert_not_upgraded(setup: &Setup) {
    let engine = open(setup);
    assert_eq!(engine.version().unwrap(), 1);
    assert_eq!(engine.object_store_names().unwrap(), vec![STORE.to_owned()]);
    let records = all(&engine);
    assert_eq!(keys(&records), vec![number(1.0)]);
    assert_eq!(records[0].value, b"before");
    assert!(set_aside(&setup.path).is_empty());
    // It still takes writes.
    put(&engine, 3, number(3.0), b"after");
    engine.commit_transaction(3).unwrap();
}

#[test]
fn closing_a_database_during_an_upgrade_discards_the_upgrade() {
    let setup = setup();
    let engine = store_at_version_one(&setup);
    engine.begin_upgrade().unwrap();
    upgrade_partly(&engine);
    drop(engine);
    assert_not_upgraded(&setup);
}

#[test]
fn closing_a_database_whose_upgrade_can_not_be_undone_discards_the_upgrade() {
    let setup = setup();
    let engine = store_at_version_one(&setup);
    let earlier = {
        let transaction = engine.shared.begin_write().unwrap();
        let savepoint = transaction.ephemeral_savepoint().unwrap();
        transaction.commit().unwrap();
        savepoint
    };
    engine.begin_upgrade().unwrap();
    // Going back to an earlier savepoint invalidates the upgrade's.
    let mut transaction = engine.shared.begin_write().unwrap();
    transaction.restore_savepoint(&earlier).unwrap();
    transaction.commit().unwrap();
    drop(earlier);
    upgrade_partly(&engine);
    assert!(engine.finish_upgrade(false).is_err());
    drop(engine);
    assert_not_upgraded(&setup);
}

#[test]
fn a_renamed_store_keeps_its_records() {
    let setup = setup();
    let engine = store_at_version_one(&setup);
    let ids = engine.object_store_ids().unwrap();
    engine.create_store("taken", None, false).unwrap();
    assert!(engine.rename_store(STORE, "taken").is_err());
    assert!(engine.rename_store("missing", "new").is_err());
    engine.rename_store(STORE, "new").unwrap();
    assert!(
        engine
            .object_store_ids()
            .unwrap()
            .contains(&(ids[0].0, "new".to_owned()))
    );
    engine.rename_store("new", STORE).unwrap();
    assert_eq!(keys(&all(&engine)), vec![number(1.0)]);
}
