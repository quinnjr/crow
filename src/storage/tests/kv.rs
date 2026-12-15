/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use keyring_core::{CredentialStore, Entry, Error, mock};
use satellite::net::cookie_jar_crypto::{JarCryptoError, delete_key};
use satellite::storage::kv::{self, EncryptedStore, KvError, should_compact};

const SERVICE: &str = "org.satellite.kv-store";

fn mock_keyring() -> Arc<CredentialStore> {
    mock::Store::new().unwrap()
}

/// One mock keyring for the whole process, so that it outlives storage threads.
pub(crate) fn keyring() -> Option<Arc<CredentialStore>> {
    static KEYRING: OnceLock<Arc<CredentialStore>> = OnceLock::new();
    Some(KEYRING.get_or_init(mock_keyring).clone())
}

/// The account of the store's key in the credential store.
fn account(dir: &Path) -> String {
    fs::read_to_string(dir.join("kv/key.id")).unwrap()
}

fn open(keyring: &Arc<CredentialStore>, dir: &Path) -> EncryptedStore {
    kv::open(Some(keyring), dir).unwrap()
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// The stores that were moved aside.
fn set_aside(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_str().unwrap().contains("kv.unreadable-"))
        .collect()
}

#[test]
fn round_trip() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let long = "compressible ".repeat(10_000);
    let store = open(&keyring, dir.path());
    for (key, value) in [("", ""), ("kéy", "välue"), ("long", &long)] {
        store.set("a", key, value);
    }
    store.set("b", "kéy", "other");

    let check = |store: &EncryptedStore| {
        let data = store.load("a").unwrap();
        assert_eq!(data.len(), 3);
        assert_eq!(data[""], "");
        assert_eq!(data["kéy"], "välue");
        assert_eq!(data["long"], long);
        assert_eq!(store.load("b").unwrap()["kéy"], "other");
        assert!(store.load("c").unwrap().is_empty());
    };
    // Both before and after the changes are committed.
    check(&store);
    drop(store);
    check(&open(&keyring, dir.path()));
}

#[test]
fn clear_then_set_keeps_only_the_new_entry() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    store.set("a", "old", "1");
    store.set("b", "other", "1");
    drop(store);

    let store = open(&keyring, dir.path());
    store.clear("a");
    store.set("a", "new", "2");
    let keys: Vec<_> = store.load("a").unwrap().into_keys().collect();
    assert_eq!(keys, ["new"]);
    drop(store);

    let store = open(&keyring, dir.path());
    let keys: Vec<_> = store.load("a").unwrap().into_keys().collect();
    assert_eq!(keys, ["new"]);
    assert_eq!(store.load("b").unwrap().len(), 1);
}

#[test]
fn nothing_readable_on_disk() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    store.set("https://origin.example", "secret-key-name", "secret-value");
    drop(store);

    let entry = Entry::new_in_store(&keyring, SERVICE, &account(dir.path())).unwrap();
    let seed = entry.get_secret().unwrap();
    assert_eq!(seed.len(), 64);
    for file in ["store.redb", "key.pq"] {
        let bytes = fs::read(dir.path().join("kv").join(file)).unwrap();
        for text in ["origin.example", "secret-key-name", "secret-value"] {
            assert!(!contains(&bytes, text), "{text} is readable in {file}");
        }
        assert!(!bytes.windows(32).any(|window| window == &seed[..32]));
    }
}

#[test]
fn changes_are_committed_while_the_store_is_open() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    store.set("a", "key", "value");

    // Copying the files is what a crash would leave behind.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let crashed = tempfile::tempdir().unwrap();
        let path = crashed.path().join("store.redb");
        fs::copy(dir.path().join("kv/store.redb"), &path).unwrap();
        // A copy made in the middle of a commit may not open.
        if let Ok(database) = redb::Database::create(&path) &&
            let Ok(false) = EncryptedStore::is_unused(&database)
        {
            break;
        }
        assert!(Instant::now() < deadline, "the change was not committed");
    }
    assert_eq!(store.load("a").unwrap()["key"], "value");
}

#[test]
fn clearing_shrinks_the_file() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let size = || {
        fs::metadata(dir.path().join("kv/store.redb"))
            .unwrap()
            .len()
    };
    let store = open(&keyring, dir.path());
    for i in 0..2000 {
        let value: String = (0..1000)
            .map(|_| char::from(b' ' + rand::random::<u8>() % 90))
            .collect();
        store.set("a", &i.to_string(), &value);
    }
    drop(store);
    assert!(size() > 1024 * 1024);

    let store = open(&keyring, dir.path());
    store.clear("a");
    drop(store);
    assert!(size() < 128 * 1024, "{} bytes are left", size());
}

#[test]
fn without_keyring_nothing_is_created() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        kv::open(None, dir.path()),
        Err(KvError::Key(JarCryptoError::NoKeyring))
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn second_process_is_refused_and_keeps_the_store() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    store.set("a", "key", "value");
    assert!(matches!(
        kv::open(Some(&keyring), dir.path()),
        Err(KvError::Database(redb::Error::DatabaseAlreadyOpen))
    ));
    assert!(set_aside(dir.path()).is_empty());
    drop(store);
    assert_eq!(
        open(&keyring, dir.path()).load("a").unwrap()["key"],
        "value"
    );
}

#[test]
fn locked_keyring_keeps_the_store() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let lock = || {
        let entry = Entry::new_in_store(&keyring, SERVICE, &account(dir.path())).unwrap();
        let credential: &mock::Cred = entry.as_any().downcast_ref().unwrap();
        credential.set_error(Error::NoStorageAccess("locked".into()));
    };

    // The first time, before there is a key. Its id is chosen ahead, so that
    // its entry can be locked.
    fs::create_dir(dir.path().join("kv")).unwrap();
    fs::write(
        dir.path().join("kv/key.id"),
        "4d3c2b1a-0f9e-4d8c-a7b6-5f4e3d2c1b0a",
    )
    .unwrap();
    lock();
    assert!(kv::open(Some(&keyring), dir.path()).is_err());
    open(&keyring, dir.path()).set("a", "key", "value");

    lock();
    assert!(kv::open(Some(&keyring), dir.path()).is_err());
    assert_eq!(
        open(&keyring, dir.path()).load("a").unwrap()["key"],
        "value"
    );
    assert!(set_aside(dir.path()).is_empty());
}

#[test]
fn store_without_its_key_is_set_aside() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");

    // Another keyring does not have the key.
    let store = open(&mock_keyring(), dir.path());
    assert!(store.load("a").unwrap().is_empty());
    drop(store);
    let aside = set_aside(dir.path());
    assert_eq!(aside.len(), 1);

    // What was moved aside still opens with its own key.
    fs::remove_dir_all(dir.path().join("kv")).unwrap();
    fs::rename(&aside[0], dir.path().join("kv")).unwrap();
    assert_eq!(
        open(&keyring, dir.path()).load("a").unwrap()["key"],
        "value"
    );
}

#[test]
fn corrupt_store_is_set_aside() {
    for contents in [&[7u8; 8192][..], &[7; 10]] {
        let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
        open(&keyring, dir.path()).set("a", "key", "value");
        fs::write(dir.path().join("kv/store.redb"), contents).unwrap();

        let store = open(&keyring, dir.path());
        assert!(store.load("a").unwrap().is_empty());
        store.set("a", "key", "new");
        drop(store);
        assert_eq!(set_aside(dir.path()).len(), 1);
        assert_eq!(open(&keyring, dir.path()).load("a").unwrap()["key"], "new");
    }
}

#[test]
fn tampered_and_swapped_entries_are_ignored() {
    const ENTRIES: redb::TableDefinition<&[u8; 32], &[u8]> = redb::TableDefinition::new("entries");
    use redb::ReadableTable;

    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    for key in ["1", "2", "3"] {
        store.set("a", key, key);
    }
    drop(store);

    // Swap the first two entries and flip a bit of the third.
    let database = redb::Database::create(dir.path().join("kv/store.redb")).unwrap();
    let transaction = database.begin_write().unwrap();
    {
        let mut table = transaction.open_table(ENTRIES).unwrap();
        let mut entries: Vec<([u8; 32], Vec<u8>)> = table
            .iter()
            .unwrap()
            .map(|entry| {
                let (key, value) = entry.unwrap();
                (*key.value(), value.value().to_vec())
            })
            .collect();
        let first = std::mem::take(&mut entries[0].1);
        entries[0].1 = std::mem::replace(&mut entries[1].1, first);
        *entries[2].1.last_mut().unwrap() ^= 1;
        for (key, value) in &entries {
            table.insert(key, &value[..]).unwrap();
        }
    }
    transaction.commit().unwrap();
    drop(database);

    assert!(open(&keyring, dir.path()).load("a").unwrap().is_empty());
}

#[test]
fn deleting_the_profile_key_removes_the_store_key() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    delete_key(&keyring, dir.path()).unwrap();
    let entry = Entry::new_in_store(&keyring, SERVICE, &account(dir.path())).unwrap();
    assert!(matches!(entry.get_secret(), Err(Error::NoEntry)));
}

#[test]
fn compaction_only_when_much_is_unused() {
    // Measured with redb 5: the stored and metadata bytes of 1000 values of
    // 4 KiB, the file just after compacting them, and after one more commit.
    let live = 4_202_132 + 66_798;
    assert!(!should_compact(8_286_208, live));
    assert!(!should_compact(16_568_320, live));
    // The same file once everything is removed.
    assert!(should_compact(16_568_320, 3_772));
    // Small files are not worth it.
    assert!(!should_compact(872_448, 3_772));
}

#[test]
fn queued_clear_without_a_store_is_nothing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        kv::queue_clear(dir.path(), &["example.com".to_owned()])
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn queued_clear_hides_the_sites() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    assert!(
        kv::queue_clear(dir.path(), &["secret-site.example".to_owned()])
            .unwrap()
            .is_some()
    );
    let pending = kv::pending_clears(&store, dir.path());
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].sites, ["secret-site.example"]);
    for entry in fs::read_dir(dir.path().join("kv/pending")).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        assert!(!contains(&bytes, "secret-site"));
    }
    pending.into_iter().for_each(kv::PendingClear::done);
    assert!(kv::pending_clears(&store, dir.path()).is_empty());
}

#[test]
fn queued_clear_is_read_while_the_keyring_is_locked() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let store = open(&keyring, dir.path());
    assert!(
        kv::queue_clear(dir.path(), &["example.com".to_owned()])
            .unwrap()
            .is_some()
    );
    // Not a request: what a request looks like while it is being written.
    fs::write(dir.path().join("kv/pending/.tmpAbCdEf"), b"partial").unwrap();

    let entry = Entry::new_in_store(&keyring, SERVICE, &account(dir.path())).unwrap();
    let credential: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    credential.set_error(Error::NoStorageAccess("locked".into()));
    let pending = kv::pending_clears(&store, dir.path());
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].sites, ["example.com"]);
    assert!(dir.path().join("kv/pending/.tmpAbCdEf").exists());
}

#[test]
fn moved_profile_keeps_its_storage() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    fs::create_dir(&old).unwrap();
    open(&keyring, &old).set("a", "key", "value");
    fs::rename(&old, &new).unwrap();
    assert_eq!(open(&keyring, &new).load("a").unwrap()["key"], "value");
    assert!(set_aside(&new).is_empty());
}

#[test]
fn deleting_the_profile_key_removes_those_of_set_aside_stores() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    let old_account = account(dir.path());
    // Damage the store, so that it is set aside and a new one made.
    fs::write(dir.path().join("kv/store.redb"), b"not a database").unwrap();
    drop(open(&keyring, dir.path()));
    assert_eq!(set_aside(dir.path()).len(), 1);
    let new_account = account(dir.path());
    assert_ne!(old_account, new_account);

    delete_key(&keyring, dir.path()).unwrap();
    for account in [old_account, new_account] {
        let entry = Entry::new_in_store(&keyring, SERVICE, &account).unwrap();
        assert!(matches!(entry.get_secret(), Err(Error::NoEntry)));
    }
}

#[test]
fn store_without_its_key_id_is_set_aside() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    fs::remove_file(dir.path().join("kv/key.id")).unwrap();

    let store = open(&keyring, dir.path());
    assert!(store.load("a").unwrap().is_empty());
    drop(store);
    assert_eq!(set_aside(dir.path()).len(), 1);
}

#[test]
fn store_in_a_newer_format_is_kept() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    // The format version of both of redb's commit slots.
    let path = dir.path().join("kv/store.redb");
    let mut contents = fs::read(&path).unwrap();
    contents[64] = 9;
    contents[192] = 9;
    fs::write(&path, &contents).unwrap();

    assert!(kv::open(Some(&keyring), dir.path()).is_err());
    assert!(set_aside(dir.path()).is_empty());
    assert_eq!(fs::read(&path).unwrap(), contents);
}

#[test]
fn store_with_a_damaged_key_id_is_set_aside() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    fs::write(dir.path().join("kv/key.id"), [0xff, 0xfe, 0x00]).unwrap();

    let store = open(&keyring, dir.path());
    assert!(store.load("a").unwrap().is_empty());
    drop(store);
    assert_eq!(set_aside(dir.path()).len(), 1);
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn copied_profile_gets_a_key_of_its_own() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let original = dir.path().join("original");
    fs::create_dir(&original).unwrap();
    open(&keyring, &original).set("a", "key", "value");

    // A copy that is deleted before it is ever opened leaves the original's key.
    let unopened = dir.path().join("unopened");
    copy_dir(&original, &unopened);
    delete_key(&keyring, &unopened).unwrap();
    assert_eq!(open(&keyring, &original).load("a").unwrap()["key"], "value");

    let copy = dir.path().join("copy");
    copy_dir(&original, &copy);
    assert_eq!(open(&keyring, &copy).load("a").unwrap()["key"], "value");
    assert_ne!(account(&copy), account(&original));
    delete_key(&keyring, &copy).unwrap();
    assert_eq!(open(&keyring, &original).load("a").unwrap()["key"], "value");
    assert!(set_aside(&original).is_empty());
}

#[test]
fn store_locked_by_another_process_is_refused() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    open(&keyring, dir.path()).set("a", "key", "value");
    let lock = fs::File::options()
        .write(true)
        .open(dir.path().join("kv/lock"))
        .unwrap();
    lock.lock().unwrap();
    assert!(kv::open(Some(&keyring), dir.path()).is_err());
    drop(lock);
    assert_eq!(
        open(&keyring, dir.path()).load("a").unwrap()["key"],
        "value"
    );
    assert!(set_aside(dir.path()).is_empty());
}

#[test]
fn queued_clear_survives_the_copy_getting_its_own_key() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let original = dir.path().join("original");
    fs::create_dir(&original).unwrap();
    open(&keyring, &original).set("a", "key", "value");
    assert!(
        kv::queue_clear(&original, &["example.com".to_owned()])
            .unwrap()
            .is_some()
    );

    let copy = dir.path().join("copy");
    copy_dir(&original, &copy);
    let store = open(&keyring, &copy);
    assert_ne!(account(&copy), account(&original));
    let pending = kv::pending_clears(&store, &copy);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].sites, ["example.com"]);
}

#[test]
fn copy_does_not_keep_a_key_its_original_set_aside() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let original = dir.path().join("original");
    fs::create_dir(&original).unwrap();
    open(&keyring, &original).set("a", "key", "value");
    let copy = dir.path().join("copy");
    copy_dir(&original, &copy);

    // The original's store is set aside and a new one made.
    fs::write(original.join("kv/store.redb"), b"not a database").unwrap();
    drop(open(&keyring, &original));
    assert_eq!(set_aside(&original).len(), 1);

    assert_eq!(open(&keyring, &copy).load("a").unwrap()["key"], "value");
    delete_key(&keyring, &original).unwrap();
    assert_eq!(open(&keyring, &copy).load("a").unwrap()["key"], "value");
    assert!(set_aside(&copy).is_empty());
}

#[test]
fn a_copy_is_not_opened_while_the_previous_key_is_locked() {
    let (keyring, dir) = (mock_keyring(), tempfile::tempdir().unwrap());
    let original = dir.path().join("original");
    fs::create_dir(&original).unwrap();
    open(&keyring, &original).set("a", "key", "value");
    assert!(
        kv::queue_clear(&original, &["example.com".to_owned()])
            .unwrap()
            .is_some()
    );
    let copy = dir.path().join("copy");
    copy_dir(&original, &copy);
    drop(open(&keyring, &copy));

    let entry = Entry::new_in_store(&keyring, SERVICE, &account(&original)).unwrap();
    let credential: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    credential.set_error(Error::NoStorageAccess("locked".into()));
    // Requests sealed to the previous key would be lost.
    assert!(kv::open(Some(&keyring), &copy).is_err());
    assert_eq!(fs::read_dir(copy.join("kv/pending")).unwrap().count(), 1);
}
