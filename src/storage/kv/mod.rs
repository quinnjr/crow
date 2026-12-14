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
//! - `key.id` names the key in the credential store. It is random, not the
//!   profile's path, so a profile that is moved keeps its key.
//! - `key.pq` holds the random 256-bit data key that the entry keys are derived
//!   from, sealed with ML-KEM-768 and AES-256-GCM as in
//!   [`crate::net::cookie_jar_crypto`]. The ML-KEM private key is in the
//!   operating system's credential store and never on the disk.
//!
//! - `public.key` is the public half of the ML-KEM key. With it, a request to
//!   clear sites' data can be sealed while the store can't be opened, and
//!   carried out when it next is ([`queue_clear`]).
//!
//! The file still shows how many entries there are, their approximate sizes, and
//! which belong to the same origin. Someone who can write to the profile can
//! put back an older copy of the whole store. They can also replace
//! `public.key` with a key of their own while another process has the store
//! open, and so read which sites are cleared until the store is next opened,
//! when `public.key` is written again from the credential store.

mod store;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use keyring_core::CredentialStore;
use log::warn;
use zeroize::Zeroizing;

use self::store::DATA_KEY_LEN;
pub use self::store::{EncryptedStore, should_compact};
use crate::net::cookie_jar_crypto::{
    JarCryptoError, KV_STORE, PUBLIC_KEY_LEN, delete_key_for, open_for, public_key_for, seal_for,
    seal_to_public_key, set_aside, write_private,
};

const DIRECTORY: &str = "kv";
/// How redb begins the error for a file in a format newer than it knows.
const NEWER_FORMAT: &str = "Expected file format version";
const KEY_FILE: &str = "key.pq";
/// The account of the store's key in the credential store: a random id, so the
/// profile keeps its key when it is moved.
const KEY_ID_FILE: &str = "key.id";
const STORE_FILE: &str = "store.redb";

/// The public key that sealed requests to clear data use.
const PUBLIC_KEY_FILE: &str = "public.key";
/// Requests to clear data that came while the store could not be opened.
const PENDING_DIRECTORY: &str = "pending";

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
            // A format that another version of redb reads.
            KvError::Database(redb::Error::UpgradeRequired(_)) => false,
            KvError::Database(redb::Error::Corrupted(message)) => {
                !message.starts_with(NEWER_FORMAT)
            },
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
        Ok(sealed) => {
            let account = match key_account(&directory) {
                // The key can't be found without its id.
                Err(KvError::Key(JarCryptoError::Io(error)))
                    if error.kind() == io::ErrorKind::NotFound =>
                {
                    return Err(JarCryptoError::MissingKey.into());
                },
                account => account?,
            };
            open_for(&KV_STORE, keyring, &account, &sealed)?
        },
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && EncryptedStore::is_unused(&database)? =>
        {
            // An earlier attempt may have chosen the id, and failed to store the key.
            let account = match key_account(&directory) {
                Ok(account) => account,
                Err(_) => create_key_account(&directory)?,
            };
            create_data_key(keyring, &account, &key_path)?
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(JarCryptoError::MissingKey.into());
        },
        Err(error) => return Err(error.into()),
    };
    let key: &[u8; DATA_KEY_LEN] = key[..].try_into().map_err(|_| JarCryptoError::Format)?;

    let public_key_path = directory.join(PUBLIC_KEY_FILE);
    let public_key = public_key_for(&KV_STORE, keyring, &key_account(&directory)?)?;
    if fs::read(&public_key_path).ok().as_ref() != Some(&public_key) {
        write_private(&public_key_path, &public_key)?;
    }
    Ok(EncryptedStore::new(database, store_path, key)?)
}

/// A request to clear the data of some sites, made while the store could not
/// be opened.
pub struct PendingClear {
    path: PathBuf,
    pub sites: Vec<String>,
}

impl PendingClear {
    /// The file that holds the request.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Forget the request, once it has been carried out and flushed.
    pub fn done(self) {
        if let Err(error) = fs::remove_file(&self.path) {
            warn!("Could not remove a request to clear storage: {error}");
        }
    }
}

/// The name of a request's file, by which it can be recorded as carried out.
pub fn pending_clear_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Remove the file of the request named `name`. Returns whether it is gone.
pub fn remove_pending_clear(config_dir: &Path, name: &str) -> bool {
    // A name that is not a file name is not one of ours.
    if name.is_empty() || Path::new(name).file_name() != Some(name.as_ref()) {
        return false;
    }
    let path = config_dir
        .join(DIRECTORY)
        .join(PENDING_DIRECTORY)
        .join(name);
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => true,
        Err(error) => {
            warn!("Could not remove a request to clear storage: {error}");
            false
        },
    }
}

/// Record that the data of `sites` is to be cleared when the store can next be
/// opened. This needs no key from the credential store: the request is sealed
/// to the store's public key, so only the store's owner can read which sites
/// they were.
///
/// Returns the request's file, or `None` if there is no store, so nothing to
/// clear.
pub fn queue_clear(config_dir: &Path, sites: &[String]) -> Result<Option<PathBuf>, KvError> {
    let directory = config_dir.join(DIRECTORY);
    let public_key = match fs::read(directory.join(PUBLIC_KEY_FILE)) {
        Ok(public_key) if public_key.len() == PUBLIC_KEY_LEN => public_key,
        Ok(_) => return Err(JarCryptoError::Format.into()),
        // A store that was never opened has nothing to clear.
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && !directory.join(STORE_FILE).exists() =>
        {
            return Ok(None);
        },
        Err(error) => return Err(error.into()),
    };
    let request = serde_json::to_vec(sites).map_err(JarCryptoError::Json)?;
    let sealed = seal_to_public_key(&KV_STORE, &public_key, &request)?;
    let pending = directory.join(PENDING_DIRECTORY);
    create_private_dir(&pending)?;
    let path = pending.join(format!("{}.pq", uuid::Uuid::new_v4()));
    write_private(&path, &sealed)?;
    Ok(Some(path))
}

/// When a request to clear sites was last added or removed, if there are any.
/// A process that has the store open checks this to see requests that other
/// processes made.
pub fn pending_clears_changed_at(config_dir: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(config_dir.join(DIRECTORY).join(PENDING_DIRECTORY))
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The requests from [`queue_clear`], oldest first. Requests that can never
/// be read are dropped, and those that can't be read now are kept for later.
pub fn pending_clears(
    keyring: Option<&Arc<CredentialStore>>,
    config_dir: &Path,
) -> Vec<PendingClear> {
    read_pending_clears(keyring, config_dir, |_| false).requests
}

/// What [`read_pending_clears`] found.
#[derive(Default)]
pub struct PendingClears {
    /// The requests that were read, oldest first.
    pub requests: Vec<PendingClear>,
    /// Whether there are requests that could not be read now, but may be later.
    pub kept: bool,
}

/// Like [`pending_clears`], without the requests whose file `skip` names.
pub fn read_pending_clears(
    keyring: Option<&Arc<CredentialStore>>,
    config_dir: &Path,
    skip: impl Fn(&Path) -> bool,
) -> PendingClears {
    let mut found = PendingClears::default();
    let Some(keyring) = keyring else {
        return found;
    };
    let directory = config_dir.join(DIRECTORY);
    let Ok(entries) = fs::read_dir(directory.join(PENDING_DIRECTORY)) else {
        return found;
    };
    let mut account = None;
    let mut requests: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            // Skip what is not a whole request, such as one being written.
            if entry.path().extension()? != "pq" || skip(&entry.path()) {
                return None;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok();
            Some((modified, entry.path()))
        })
        .collect();
    requests.sort();
    for (_, path) in requests {
        let account = match &account {
            Some(account) => account,
            None => match key_account(&directory) {
                Ok(id) => account.insert(id),
                Err(error) => {
                    warn!("Can't read requests to clear storage: {error:?}");
                    found.kept = true;
                    return found;
                },
            },
        };
        let sites = fs::read(&path)
            .map_err(JarCryptoError::from)
            .and_then(|sealed| open_for(&KV_STORE, keyring, account, &sealed))
            .and_then(|request| Ok(serde_json::from_slice(&request)?));
        match sites {
            Ok(sites) => found.requests.push(PendingClear { path, sites }),
            Err(error) if error.is_transient() => {
                warn!("Keeping a request to clear storage that can't be read now: {error:?}");
                found.kept = true;
            },
            Err(error) => {
                warn!("Dropping a request to clear storage that can't be read: {error:?}");
                let _ = fs::remove_file(&path);
            },
        }
    }
    found
}

/// The account of the store's key in the credential store.
fn key_account(directory: &Path) -> Result<String, KvError> {
    let id = fs::read(directory.join(KEY_ID_FILE))?;
    // A damaged id can never name the key.
    let id = std::str::from_utf8(&id)
        .ok()
        .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok())
        .ok_or(JarCryptoError::Format)?;
    Ok(id.to_string())
}

fn create_key_account(directory: &Path) -> Result<String, KvError> {
    let id = uuid::Uuid::new_v4().to_string();
    write_private(&directory.join(KEY_ID_FILE), id.as_bytes())?;
    Ok(id)
}

/// Remove the keys of the profile's store from the credential store, for when
/// the profile is deleted: that of the store, and those of the stores that were
/// set aside because they could not be read.
pub fn delete_key(keyring: &Arc<CredentialStore>, config_dir: &Path) -> Result<(), JarCryptoError> {
    let entries = match fs::read_dir(config_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let set_aside_prefix = format!("{DIRECTORY}.unreadable-");
    let mut result = Ok(());
    for entry in entries {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name != DIRECTORY && !name.starts_with(&set_aside_prefix) {
            continue;
        }
        let deleted = match key_account(&config_dir.join(&*name)) {
            Ok(account) => delete_key_for(&KV_STORE, keyring, &account),
            // A store without a key, so no key to delete.
            Err(KvError::Key(JarCryptoError::Io(error)))
                if error.kind() == io::ErrorKind::NotFound =>
            {
                Ok(())
            },
            Err(KvError::Key(error)) => Err(error),
            Err(KvError::Database(_)) => Err(JarCryptoError::Format),
        };
        // Delete what can be, even after a failure.
        if result.is_ok() {
            result = deleted;
        }
    }
    result
}

fn create_data_key(
    keyring: &Arc<CredentialStore>,
    account: &str,
    path: &Path,
) -> Result<Zeroizing<Vec<u8>>, KvError> {
    let key = Zeroizing::new(rand::random::<[u8; DATA_KEY_LEN]>());
    let sealed = seal_for(&KV_STORE, keyring, account, &key[..])?;
    // Entries written with a key that can't be recovered would be lost.
    let opened = open_for(&KV_STORE, keyring, account, &sealed)?;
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
