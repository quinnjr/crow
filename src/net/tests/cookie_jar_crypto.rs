/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::sync::Arc;

use keyring_core::{CredentialStore, Entry};
use satellite::net::cookie_jar_crypto::*;

fn mock_store() -> Arc<CredentialStore> {
    keyring_core::mock::Store::new().unwrap()
}

#[test]
fn round_trip() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    let sealed = seal(&store, dir.path(), b"{\"hello\":1}").unwrap();
    assert_eq!(
        &open(&store, dir.path(), &sealed).unwrap()[..],
        b"{\"hello\":1}"
    );
}

#[test]
fn key_is_in_keyring_not_on_disk() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&store), &vec![1u8, 2, 3], dir.path()).unwrap();

    let files: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files, vec![JAR_FILE]);

    let entry = Entry::new_in_store(&store, KEYRING_SERVICE, &keyring_account(dir.path())).unwrap();
    assert_eq!(entry.get_secret().unwrap().len(), 64);
}

#[test]
fn tamper_is_rejected() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    let mut sealed = seal(&store, dir.path(), b"secret").unwrap();
    let last = sealed.len() - 1;
    sealed[last] ^= 1;
    assert!(matches!(
        open(&store, dir.path(), &sealed),
        Err(JarCryptoError::Decrypt)
    ));
    sealed[last] ^= 1;
    sealed[20] ^= 1; // KEM ciphertext: implicit rejection -> wrong key
    assert!(open(&store, dir.path(), &sealed).is_err());
}

#[test]
fn other_profile_cannot_open() {
    let store = mock_store();
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let sealed = seal(&store, a.path(), b"secret").unwrap();
    seal(&store, b.path(), b"other").unwrap();
    assert!(open(&store, b.path(), &sealed).is_err());
}

#[test]
fn missing_key_cannot_open_and_is_not_created() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    let sealed = seal(&store, dir.path(), b"secret").unwrap();
    delete_key(&store, dir.path()).unwrap();
    assert!(matches!(
        open(&store, dir.path(), &sealed),
        Err(JarCryptoError::MissingKey)
    ));
    // Reading must not quietly create a fresh key.
    assert!(matches!(
        open(&store, dir.path(), &sealed),
        Err(JarCryptoError::MissingKey)
    ));
}

#[test]
fn migrates_legacy_json() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(LEGACY_JAR_FILE), b"[1,2,3]").unwrap();
    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    write_jar(Some(&store), &jar, dir.path()).unwrap();
    assert!(!dir.path().join(LEGACY_JAR_FILE).exists());
    let plain = fs::read(dir.path().join(JAR_FILE)).unwrap();
    assert!(!plain.windows(5).any(|w| w == b"1,2,3"));
    let again: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(again, vec![1, 2, 3]);
}

#[test]
fn without_keyring_nothing_is_persisted() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(LEGACY_JAR_FILE), b"[1,2,3]").unwrap();
    let jar: Vec<u8> = read_jar(None, dir.path()).unwrap();
    assert!(matches!(
        write_jar(None, &jar, dir.path()),
        Err(JarCryptoError::NoKeyring)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn unreadable_jar_is_set_aside_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&mock_store()), &vec![1u8, 2, 3], dir.path()).unwrap();
    let original = fs::read(dir.path().join(JAR_FILE)).unwrap();

    // A different keyring has no key for this profile, so the jar can't be read.
    let other_keyring = mock_store();
    assert!(read_jar::<Vec<u8>>(Some(&other_keyring), dir.path()).is_none());
    assert!(!dir.path().join(JAR_FILE).exists());
    write_jar(Some(&other_keyring), &vec![9u8], dir.path()).unwrap();

    let aside: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("cookie_jar.pq.unreadable-"))
        .collect();
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read(dir.path().join(&aside[0])).unwrap(), original);
}

#[test]
fn legacy_json_kept_when_keyring_fails() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(LEGACY_JAR_FILE), b"[1,2,3]").unwrap();
    let entry = Entry::new_in_store(&store, KEYRING_SERVICE, &keyring_account(dir.path())).unwrap();
    let mock: &keyring_core::mock::Cred = entry.as_any().downcast_ref().unwrap();
    mock.set_error(keyring_core::Error::NoStorageAccess("locked".into()));

    assert!(write_jar(Some(&store), &vec![1u8, 2, 3], dir.path()).is_err());
    assert!(dir.path().join(LEGACY_JAR_FILE).exists());
    assert!(!dir.path().join(JAR_FILE).exists());
}

#[test]
fn temporarily_unreadable_jar_is_kept_and_not_overwritten() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&store), &vec![1u8, 2, 3], dir.path()).unwrap();
    let original = fs::read(dir.path().join(JAR_FILE)).unwrap();

    // The keyring refuses access this once, as when the unlock prompt is dismissed.
    let entry = Entry::new_in_store(&store, KEYRING_SERVICE, &keyring_account(dir.path())).unwrap();
    let mock: &keyring_core::mock::Cred = entry.as_any().downcast_ref().unwrap();
    mock.set_error(keyring_core::Error::NoStorageAccess("dismissed".into()));
    assert!(read_jar::<Vec<u8>>(Some(&store), dir.path()).is_none());

    assert!(matches!(
        write_jar(Some(&store), &vec![9u8], dir.path()),
        Err(JarCryptoError::Held)
    ));
    assert_eq!(fs::read(dir.path().join(JAR_FILE)).unwrap(), original);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

    // Next session, the keyring answers and the jar is intact.
    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(jar, vec![1, 2, 3]);
    write_jar(Some(&store), &jar, dir.path()).unwrap();
}

#[test]
fn no_keyring_keeps_existing_jar() {
    let store = mock_store();
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&store), &vec![1u8, 2, 3], dir.path()).unwrap();
    assert!(read_jar::<Vec<u8>>(None, dir.path()).is_none());
    assert!(matches!(
        write_jar(None, &vec![9u8], dir.path()),
        Err(JarCryptoError::Held)
    ));
    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(jar, vec![1, 2, 3]);
}
