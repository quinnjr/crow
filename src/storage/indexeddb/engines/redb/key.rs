/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The keys of the IndexedDB databases.
//!
//! One data key serves every database of a profile's client storage. It is kept
//! in `indexeddb-key/` at the top of the client storage directory, sealed to a
//! key in the operating system's credential store as for `localStorage`
//! ([`crate::storage::kv`]):
//!
//! - `key.id`, a random id that names the key in the credential store.
//! - `key.pq`, the random 256-bit data key, sealed with ML-KEM-768 and
//!   AES-256-GCM as in [`crate::net::cookie_jar_crypto`].
//!
//! Each database is encrypted with its own key, derived from the data key and
//! the name of its directory, so a database file moved to another directory
//! can't be read.
//!
//! Temporary client storage, which is removed when the browser exits, gets a
//! random data key that is never written down.
//!
//! A data key that the credential store does not open is set aside as
//! `key.pq.unreadable-*` and `key.id.unreadable-*`, and replaced, but never
//! deleted: a credential store that is locked may answer as if it had no key.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, io};

use hkdf::Hkdf;
use keyring_core::CredentialStore;
use log::warn;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::net::cookie_jar_crypto::{
    INDEXEDDB, JarCryptoError, delete_key_for, open_for, seal_for, set_aside, write_private,
};
use crate::storage::client_storage::CLIENT_STORAGE_DIRECTORY;

pub(crate) const KEY_LEN: usize = 32;
const KEY_DIRECTORY: &str = "indexeddb-key";
const KEY_FILE: &str = "key.pq";
const KEY_ID_FILE: &str = "key.id";

type DataKey = Zeroizing<[u8; KEY_LEN]>;

/// The data keys opened so far, by the client storage directory they serve.
fn opened_keys() -> &'static Mutex<HashMap<PathBuf, Arc<DataKey>>> {
    static KEYS: std::sync::OnceLock<Mutex<HashMap<PathBuf, Arc<DataKey>>>> =
        std::sync::OnceLock::new();
    KEYS.get_or_init(Default::default)
}

/// The client storage directory that holds the database in `database_dir`.
///
/// Databases live in `<storage>/bottles/<cluster>/<id>`. A directory elsewhere
/// is its own storage directory.
fn storage_dir(database_dir: &Path) -> PathBuf {
    database_dir
        .parent()
        .and_then(Path::parent)
        .filter(|bottles| bottles.file_name().is_some_and(|name| name == "bottles"))
        .and_then(Path::parent)
        .unwrap_or(database_dir)
        .to_path_buf()
}

/// The key of the database in `database_dir`, in client storage that is
/// `temporary`, or kept in the profile.
///
/// Fails with [`JarCryptoError::NoKeyring`] without a credential store, unless
/// the storage is temporary. A data key that can no longer be opened is set
/// aside and replaced, so the databases encrypted with it will start over.
pub(crate) fn database_key(
    keyring: Option<&Arc<CredentialStore>>,
    database_dir: &Path,
    temporary: bool,
) -> Result<DataKey, JarCryptoError> {
    let storage = storage_dir(database_dir);
    let data_key = {
        let mut keys = opened_keys().lock().unwrap_or_else(PoisonError::into_inner);
        match keys.get(&storage) {
            Some(key) => key.clone(),
            None => {
                let key = if temporary {
                    Zeroizing::new(rand::random::<[u8; KEY_LEN]>())
                } else {
                    let keyring = keyring.ok_or(JarCryptoError::NoKeyring)?;
                    load_or_create(keyring, &storage.join(KEY_DIRECTORY))?
                };
                let key = Arc::new(key);
                keys.insert(storage, key.clone());
                key
            },
        }
    };
    let name = database_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let keys = Hkdf::<Sha256>::new(Some(b"satellite indexeddb v1"), &data_key[..]);
    let mut key = Zeroizing::new([0; KEY_LEN]);
    keys.expand(format!("database {name}").as_bytes(), &mut key[..])
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    Ok(key)
}

/// Forget the data keys opened so far, as a new process would.
#[cfg(test)]
pub(crate) fn forget_opened_keys() {
    opened_keys()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

fn load_or_create(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
) -> Result<DataKey, JarCryptoError> {
    create_private_dir(directory)?;
    let key_path = directory.join(KEY_FILE);
    let opened = match fs::read(&key_path) {
        Ok(sealed) => match key_account(directory) {
            Ok(account) => open_for(&INDEXEDDB, keyring, &account, &sealed),
            // The key can't be found without its id.
            Err(JarCryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                Err(JarCryptoError::MissingKey)
            },
            Err(error) => Err(error),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return create(keyring, directory);
        },
        Err(error) => return Err(error.into()),
    };
    match opened {
        Ok(key) => key[..]
            .try_into()
            .map(Zeroizing::new)
            .map_err(|_| JarCryptoError::Format),
        Err(error) if !error.is_transient() => {
            // A credential store may say it has no such key while it is locked,
            // so the key is kept, to be brought back by hand, and not deleted.
            warn!("Setting aside the IndexedDB data key, which can't be opened: {error:?}");
            for file in [KEY_FILE, KEY_ID_FILE] {
                let path = directory.join(file);
                if path.exists() {
                    set_aside(&path);
                }
            }
            // A new key under the old id would replace the old key in the
            // credential store.
            if directory.join(KEY_ID_FILE).exists() || directory.join(KEY_FILE).exists() {
                return Err(error);
            }
            create(keyring, directory)
        },
        Err(error) => Err(error),
    }
}

fn create(keyring: &Arc<CredentialStore>, directory: &Path) -> Result<DataKey, JarCryptoError> {
    // An earlier attempt may have chosen the id, and failed to store the key.
    let account = match key_account(directory) {
        Ok(account) => account,
        Err(_) => {
            let id = uuid::Uuid::new_v4().to_string();
            write_private(&directory.join(KEY_ID_FILE), id.as_bytes())?;
            id
        },
    };
    let key = Zeroizing::new(rand::random::<[u8; KEY_LEN]>());
    let sealed = seal_for(&INDEXEDDB, keyring, &account, &key[..])?;
    // Databases encrypted with a key that can't be recovered would be lost.
    let opened = open_for(&INDEXEDDB, keyring, &account, &sealed)?;
    write_private(&directory.join(KEY_FILE), &sealed)?;
    opened[..]
        .try_into()
        .map(Zeroizing::new)
        .map_err(|_| JarCryptoError::Format)
}

fn delete(keyring: &Arc<CredentialStore>, directory: &Path) -> Result<(), JarCryptoError> {
    match key_account(directory) {
        Ok(account) => delete_key_for(&INDEXEDDB, keyring, &account),
        Err(JarCryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        // A damaged id names no key.
        Err(JarCryptoError::Format) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Remove the data key of the IndexedDB databases of the profile in
/// `config_dir` from the credential store. Once it is gone, the databases start
/// over empty. A profile without a key has none to remove.
pub fn delete_key(keyring: &Arc<CredentialStore>, config_dir: &Path) -> Result<(), JarCryptoError> {
    let storage = config_dir.join(CLIENT_STORAGE_DIRECTORY);
    opened_keys()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&storage);
    delete(keyring, &storage.join(KEY_DIRECTORY))
}

fn key_account(directory: &Path) -> Result<String, JarCryptoError> {
    let id = fs::read(directory.join(KEY_ID_FILE))?;
    // A damaged id can never name the key.
    let id = std::str::from_utf8(&id)
        .ok()
        .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok())
        .ok_or(JarCryptoError::Format)?;
    Ok(id.to_string())
}

/// Create `path` and its parents, readable only by the owner on Unix.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use keyring_core::mock;

    use super::*;

    fn database_dir(root: &Path, id: &str) -> PathBuf {
        root.join("client-storage-v1")
            .join("bottles")
            .join("a")
            .join(id)
    }

    #[test]
    fn databases_of_one_storage_get_different_lasting_keys() {
        let root = tempfile::tempdir().unwrap();
        let keyring: Arc<CredentialStore> = mock::Store::new().unwrap();
        let first = database_key(Some(&keyring), &database_dir(root.path(), "one"), false).unwrap();
        let second =
            database_key(Some(&keyring), &database_dir(root.path(), "two"), false).unwrap();
        assert_ne!(first, second);
        assert!(
            root.path()
                .join("client-storage-v1/indexeddb-key/key.pq")
                .exists()
        );

        // Opening the data key again, as a new process would, gives the same keys.
        forget_opened_keys();
        let again = database_key(Some(&keyring), &database_dir(root.path(), "one"), false).unwrap();
        assert_eq!(first, again);
    }

    #[test]
    fn there_is_no_key_without_a_keyring() {
        let root = tempfile::tempdir().unwrap();
        let error = database_key(None, &database_dir(root.path(), "one"), false).unwrap_err();
        assert!(matches!(error, JarCryptoError::NoKeyring));
        assert!(!root.path().join("client-storage-v1/indexeddb-key").exists());
    }

    #[test]
    fn temporary_storage_needs_no_keyring_and_writes_no_key() {
        let root = tempfile::tempdir().unwrap();
        // Temporary storage need not be in a directory named so.
        let directory = database_dir(root.path(), "one");
        let key = database_key(None, &directory, true).unwrap();
        assert_eq!(key, database_key(None, &directory, true).unwrap());
        assert!(!root.path().join("client-storage-v1/indexeddb-key").exists());
    }

    #[test]
    fn deleting_the_profile_keys_removes_the_indexeddb_key() {
        let config = tempfile::tempdir().unwrap();
        let keyring: Arc<CredentialStore> = mock::Store::new().unwrap();
        let directory = config.path().join("client-storage-v1/bottles/a/one");
        let first = database_key(Some(&keyring), &directory, false).unwrap();
        crate::net::cookie_jar_crypto::delete_key(&keyring, config.path()).unwrap();
        forget_opened_keys();
        let second = database_key(Some(&keyring), &directory, false).unwrap();
        assert_ne!(first, second);
    }

    fn set_aside(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".unreadable-"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_key_the_keyring_does_not_open_is_set_aside_not_deleted() {
        let root = tempfile::tempdir().unwrap();
        let directory = database_dir(root.path(), "one");
        let key_directory = root.path().join("client-storage-v1").join(KEY_DIRECTORY);
        let keyring: Arc<CredentialStore> = mock::Store::new().unwrap();
        let first = database_key(Some(&keyring), &directory, false).unwrap();

        // A keyring that says it has no such key, as one that is not unlocked
        // yet may, gets a new key, and the old one is kept.
        let other: Arc<CredentialStore> = mock::Store::new().unwrap();
        forget_opened_keys();
        let second = database_key(Some(&other), &directory, false).unwrap();
        assert_ne!(first, second);
        let aside = set_aside(&key_directory);
        assert_eq!(aside.len(), 2, "{aside:?}");

        // The old key can still be brought back.
        for name in aside {
            let original = name.split(".unreadable-").next().unwrap().to_owned();
            fs::rename(key_directory.join(&name), key_directory.join(original)).unwrap();
        }
        forget_opened_keys();
        let again = database_key(Some(&keyring), &directory, false).unwrap();
        assert_eq!(first, again);
    }

    #[test]
    fn a_lost_key_is_replaced() {
        let root = tempfile::tempdir().unwrap();
        let keyring: Arc<CredentialStore> = mock::Store::new().unwrap();
        let directory = database_dir(root.path(), "one");
        let first = database_key(Some(&keyring), &directory, false).unwrap();
        delete(
            &keyring,
            &root.path().join("client-storage-v1").join(KEY_DIRECTORY),
        )
        .unwrap();
        forget_opened_keys();
        let second = database_key(Some(&keyring), &directory, false).unwrap();
        assert_ne!(first, second);
    }
}
