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

use super::CacheError;
use crate::net::cookie_jar_crypto::{
    HTTP_CACHE, JarCryptoError, delete_key_for, open_for, seal_for, write_private,
};

pub(crate) const DATA_KEY_LEN: usize = 32;
const KEY_FILE: &str = "key.pq";
const KEY_ID_FILE: &str = "key.id";

/// The data key of the cache in `directory`, creating one if the cache is new.
///
/// `cache_is_unused` says whether nothing was ever stored in the cache. A cache
/// that was used and has no key can never be read again
/// ([`JarCryptoError::MissingKey`]).
pub(crate) fn load_or_create(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
    cache_is_unused: impl FnOnce() -> Result<bool, CacheError>,
) -> Result<Zeroizing<[u8; DATA_KEY_LEN]>, CacheError> {
    let key_path = directory.join(KEY_FILE);
    let key = match fs::read(&key_path) {
        Ok(sealed) => {
            let account = match key_account(directory) {
                // The key can't be found without its id.
                Err(CacheError::Key(JarCryptoError::Io(error)))
                    if error.kind() == io::ErrorKind::NotFound =>
                {
                    return Err(JarCryptoError::MissingKey.into());
                },
                account => account?,
            };
            open_for(&HTTP_CACHE, keyring, &account, &sealed)?
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound && cache_is_unused()? => {
            // An earlier attempt may have chosen the id, and failed to store the key.
            let account = match key_account(directory) {
                Ok(account) => account,
                Err(_) => create_key_account(directory)?,
            };
            create_data_key(keyring, &account, &key_path)?
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(JarCryptoError::MissingKey.into());
        },
        Err(error) => return Err(JarCryptoError::from(error).into()),
    };
    let key: [u8; DATA_KEY_LEN] = key[..].try_into().map_err(|_| JarCryptoError::Format)?;
    Ok(Zeroizing::new(key))
}

/// Remove the data key of the cache in `directory` from the credential store. A
/// directory without a key has none to remove.
pub(crate) fn delete(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
) -> Result<(), JarCryptoError> {
    match key_account(directory) {
        Ok(account) => delete_key_for(&HTTP_CACHE, keyring, &account),
        Err(CacheError::Key(JarCryptoError::Io(error)))
            if error.kind() == io::ErrorKind::NotFound =>
        {
            Ok(())
        },
        // A damaged id names no key.
        Err(CacheError::Key(JarCryptoError::Format)) => Ok(()),
        Err(CacheError::Key(error)) => Err(error),
        Err(CacheError::Database(_)) => Err(JarCryptoError::Format),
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
fn key_account(directory: &Path) -> Result<String, CacheError> {
    let id = fs::read(directory.join(KEY_ID_FILE)).map_err(JarCryptoError::from)?;
    // A damaged id can never name the key.
    let id = std::str::from_utf8(&id)
        .ok()
        .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok())
        .ok_or(JarCryptoError::Format)?;
    Ok(id.to_string())
}

fn create_key_account(directory: &Path) -> Result<String, CacheError> {
    let id = uuid::Uuid::new_v4().to_string();
    write_private(&directory.join(KEY_ID_FILE), id.as_bytes()).map_err(JarCryptoError::from)?;
    Ok(id)
}

fn create_data_key(
    keyring: &Arc<CredentialStore>,
    account: &str,
    path: &Path,
) -> Result<Zeroizing<Vec<u8>>, CacheError> {
    let key = Zeroizing::new(rand::random::<[u8; DATA_KEY_LEN]>());
    let sealed = seal_for(&HTTP_CACHE, keyring, account, &key[..])?;
    // Entries stored with a key that can't be recovered would be lost.
    let opened = open_for(&HTTP_CACHE, keyring, account, &sealed)?;
    write_private(path, &sealed).map_err(JarCryptoError::from)?;
    Ok(opened)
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
