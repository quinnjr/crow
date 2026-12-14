/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The data key of the disk cache, kept beside it and sealed to a key in the
//! operating system's credential store, as for `localStorage`
//! ([`crate::storage::kv`]).
//!
//! The cache's directory holds:
//!
//! - `key.id`, a random id that names the key in the credential store, so that
//!   a directory that is moved keeps its key.
//! - `key.pq`, the random 256-bit data key, sealed with ML-KEM-768 and
//!   AES-256-GCM as in [`crate::net::cookie_jar_crypto`].
//!
//! Unlike `localStorage`, a cache whose key is lost is simply started over: what
//! it held can be fetched again.

use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use keyring_core::CredentialStore;
use log::warn;
use zeroize::Zeroizing;

use crate::net::cookie_jar_crypto::{
    HTTP_CACHE, JarCryptoError, delete_key_for, open_for, seal_for, write_private,
};

pub(crate) const DATA_KEY_LEN: usize = 32;
pub(crate) type DataKey = Zeroizing<[u8; DATA_KEY_LEN]>;
const KEY_FILE: &str = "key.pq";
const KEY_ID_FILE: &str = "key.id";

/// A new data key.
pub(crate) fn random() -> DataKey {
    Zeroizing::new(rand::random())
}

/// The data key of the cache in `directory`, or `None` if it has none yet.
pub(crate) fn load(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
) -> Result<Option<DataKey>, JarCryptoError> {
    let sealed = match fs::read(directory.join(KEY_FILE)) {
        Ok(sealed) => sealed,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let account = match key_account(directory) {
        // The key can't be found without its id.
        Err(JarCryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            return Err(JarCryptoError::MissingKey);
        },
        account => account?,
    };
    let key = open_for(&HTTP_CACHE, keyring, &account, &sealed)?;
    let key: [u8; DATA_KEY_LEN] = key[..].try_into().map_err(|_| JarCryptoError::Format)?;
    Ok(Some(Zeroizing::new(key)))
}

/// Create the data key of the cache in `directory`, which has none.
pub(crate) fn create(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
) -> Result<DataKey, JarCryptoError> {
    // An earlier attempt may have chosen the id, and failed to store the key.
    let account = match key_account(directory) {
        Ok(account) => account,
        Err(_) => create_key_account(directory)?,
    };
    let key = random();
    let sealed = seal_for(&HTTP_CACHE, keyring, &account, &key[..])?;
    // Entries stored with a key that can't be recovered would be lost.
    if open_for(&HTTP_CACHE, keyring, &account, &sealed)?[..] != key[..] {
        return Err(JarCryptoError::Decrypt);
    }
    write_private(&directory.join(KEY_FILE), &sealed)?;
    Ok(key)
}

/// Remove the data key of the cache in `directory` from the credential store. A
/// directory without a key has none to remove.
pub(crate) fn delete(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
) -> Result<(), JarCryptoError> {
    match key_account(directory) {
        Ok(account) => delete_key_for(&HTTP_CACHE, keyring, &account),
        Err(JarCryptoError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        // A damaged id names no key.
        Err(JarCryptoError::Format) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Forget the data key of the cache in `directory`: remove it from the
/// credential store, and remove its files.
pub(crate) fn discard(keyring: &Arc<CredentialStore>, directory: &Path) {
    if let Err(error) = delete(keyring, directory) {
        warn!("Could not remove the disk cache's key from the credential store: {error:?}");
    }
    for file in [KEY_FILE, KEY_ID_FILE] {
        if let Err(error) = fs::remove_file(directory.join(file)) &&
            error.kind() != io::ErrorKind::NotFound
        {
            warn!("Could not remove the disk cache's {file}: {error}");
        }
    }
}

/// The account of the cache's key in the credential store.
fn key_account(directory: &Path) -> Result<String, JarCryptoError> {
    let id = fs::read(directory.join(KEY_ID_FILE))?;
    // A damaged id can never name the key.
    let id = std::str::from_utf8(&id)
        .ok()
        .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok())
        .ok_or(JarCryptoError::Format)?;
    Ok(id.to_string())
}

fn create_key_account(directory: &Path) -> Result<String, JarCryptoError> {
    let id = uuid::Uuid::new_v4().to_string();
    write_private(&directory.join(KEY_ID_FILE), id.as_bytes())?;
    Ok(id)
}

/// Create `path` and its parents, readable only by the owner on Unix.
pub(crate) fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}
