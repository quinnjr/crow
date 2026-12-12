/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An encrypted key-value store on disk, for `localStorage`.
//!
//! Each profile has one store, in the `kv` directory of its config directory:
//!
//! - `store.redb` holds the entries. Each is encrypted with AES-256-GCM, and
//!   stored under a keyed hash of its namespace and key, so the file shows
//!   neither the origins a user visited nor the names of the keys.
//! - `key.pq` holds the random 256-bit data key that the entry keys are derived
//!   from, sealed with ML-KEM-768 and AES-256-GCM as in
//!   [`crate::net::cookie_jar_crypto`]. The ML-KEM private key is in the
//!   operating system's credential store and never on the disk.
//!
//! The file still shows how many entries there are, their approximate sizes, and
//! which belong to the same origin. Someone who can write to the profile can
//! put back an older copy of the whole store.

mod store;

use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use keyring_core::CredentialStore;
use log::warn;
use zeroize::Zeroizing;

use self::store::DATA_KEY_LEN;
pub use self::store::EncryptedStore;
use crate::net::cookie_jar_crypto::{
    JarCryptoError, SealPurpose, open_for, seal_for, set_aside, write_private,
};

const DIRECTORY: &str = "kv";
const KEY_FILE: &str = "key.pq";
const STORE_FILE: &str = "store.redb";

const KV_STORE: SealPurpose = SealPurpose {
    keyring_service: "org.satellite.kv-store",
    magic: b"SATLKV1\0",
    hkdf_info: b"satellite kv store data key v1",
};

/// Opens the operating system's credential store, if there is one. It is called
/// only when a key is needed, because it may have to wait for the user.
pub type OpenKeyring = fn() -> Option<Arc<CredentialStore>>;

#[derive(Debug)]
pub enum KvError {
    /// The data key could not be read or stored.
    Key(JarCryptoError),
    Database(redb::Error),
}

impl From<JarCryptoError> for KvError {
    fn from(error: JarCryptoError) -> Self {
        KvError::Key(error)
    }
}

impl From<io::Error> for KvError {
    fn from(error: io::Error) -> Self {
        KvError::Key(error.into())
    }
}

impl From<redb::DatabaseError> for KvError {
    fn from(error: redb::DatabaseError) -> Self {
        KvError::Database(error.into())
    }
}

impl From<redb::Error> for KvError {
    fn from(error: redb::Error) -> Self {
        KvError::Database(error)
    }
}

impl KvError {
    /// Whether the store can never be read again, as opposed to not now (the
    /// keyring is locked, or another process has the profile open).
    fn is_permanent(&self) -> bool {
        match self {
            KvError::Key(error) => !error.is_transient(),
            KvError::Database(redb::Error::Corrupted(_) | redb::Error::UpgradeRequired(_)) => true,
            // How redb reports a file that is not a database, or is cut short.
            KvError::Database(redb::Error::Io(error)) => matches!(
                error.kind(),
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
            ),
            KvError::Database(_) => false,
        }
    }
}

/// Open the profile's store, creating it if there is none.
///
/// A store that can never be read again is moved aside and a new one started. If
/// it may be readable later, this fails and leaves it alone.
pub fn open(
    keyring: Option<&Arc<CredentialStore>>,
    config_dir: &Path,
) -> Result<EncryptedStore, KvError> {
    let keyring = keyring.ok_or(JarCryptoError::NoKeyring)?;
    match try_open(keyring, config_dir) {
        Err(error) if error.is_permanent() => {
            warn!("The storage of this profile can't be read ({error:?}); moving it aside");
            set_aside(&config_dir.join(DIRECTORY));
            try_open(keyring, config_dir)
        },
        result => result,
    }
}

fn try_open(keyring: &Arc<CredentialStore>, config_dir: &Path) -> Result<EncryptedStore, KvError> {
    let directory = config_dir.join(DIRECTORY);
    create_private_dir(&directory)?;
    // The database locks its file, so only one process goes on to use the key.
    let store_path = directory.join(STORE_FILE);
    let database = EncryptedStore::open_database(&store_path)?;

    let key_path = directory.join(KEY_FILE);
    let key = match fs::read(&key_path) {
        Ok(sealed) => open_for(&KV_STORE, keyring, config_dir, &sealed)?,
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && EncryptedStore::is_unused(&database)? =>
        {
            create_data_key(keyring, config_dir, &key_path)?
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(JarCryptoError::MissingKey.into());
        },
        Err(error) => return Err(error.into()),
    };
    let key: &[u8; DATA_KEY_LEN] = key[..].try_into().map_err(|_| JarCryptoError::Format)?;
    Ok(EncryptedStore::new(database, store_path, key)?)
}

fn create_data_key(
    keyring: &Arc<CredentialStore>,
    config_dir: &Path,
    path: &Path,
) -> Result<Zeroizing<Vec<u8>>, KvError> {
    let key = Zeroizing::new(rand::random::<[u8; DATA_KEY_LEN]>());
    let sealed = seal_for(&KV_STORE, keyring, config_dir, &key[..])?;
    // Entries written with a key that can't be recovered would be lost.
    let opened = open_for(&KV_STORE, keyring, config_dir, &sealed)?;
    write_private(path, &sealed)?;
    Ok(opened)
}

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
