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
//! - `key.owner` is the path of the profile the key belongs to. A copy of a
//!   profile gets a key of its own when it is first opened, so that deleting
//!   either does not take the other's key. Until then they share it: deleting
//!   the original before the copy is opened takes the copy's key too.
//! - `lock` is locked while a process has the store open. Where the file system
//!   has no locks, the store is not opened, and local storage lasts only for
//!   the session.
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
//! put back an older copy of the whole store, and also of single entries, or
//! remove entries: each entry is bound to its namespace and key, but not to the
//! rest of the store. They can also replace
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
    JarCryptoError, KV_STORE, OpeningKeys, PUBLIC_KEY_LEN, delete_key_for, open_for, open_with,
    public_key_for, seal_for, seal_to_public_key, set_aside, write_private,
};

const DIRECTORY: &str = "kv";
/// How redb begins the error for a file in a format newer than it knows.
const NEWER_FORMAT: &str = "Expected file format version";
const KEY_FILE: &str = "key.pq";
/// The account of the store's key in the credential store: a random id, so the
/// profile keeps its key when it is moved.
const KEY_ID_FILE: &str = "key.id";
/// The id the store's key is moving to, while `key.pq` is sealed again.
const NEXT_KEY_ID_FILE: &str = "key.id.next";
/// The id the store's key had before [`claim_key`] gave it a new one, so that
/// requests to clear sites sealed to the old key can still be read.
const PREVIOUS_KEY_ID_FILE: &str = "key.id.previous";
/// The profile that the store's key belongs to, to tell a copy of a profile,
/// which needs a key of its own, from a profile that was moved.
const OWNER_FILE: &str = "key.owner";
/// Held while a process has the store open.
const LOCK_FILE: &str = "lock";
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
    let mut lock = Some(lock_directory(config_dir)?);
    match open_locked(keyring, config_dir, &mut lock) {
        Err(error) if error.is_permanent() => {
            // The lock is held until the store is set aside, so that no other
            // process sets aside the one made in its place.
            warn!("The storage of this profile can't be read ({error:?}); moving it aside");
            forget_key_if_clears_are_pending(keyring, config_dir);
            set_aside(&config_dir.join(DIRECTORY));
            drop(lock);
            let mut lock = Some(lock_directory(config_dir)?);
            open_locked(keyring, config_dir, &mut lock)
        },
        result => result,
    }
}

/// Make the store's directory if there is none, and lock it.
fn lock_directory(config_dir: &Path) -> Result<StoreLock, KvError> {
    let directory = config_dir.join(DIRECTORY);
    create_private_dir(&directory)?;
    // Only one process goes on to use the key. redb locks its file too, but
    // where the file system has no locks it goes on without one.
    lock_store(&directory)
}

/// Requests to clear sites can't be carried out in a store that is set aside,
/// so delete its key instead, which makes all of it unreadable.
fn forget_key_if_clears_are_pending(keyring: &Arc<CredentialStore>, config_dir: &Path) {
    let directory = config_dir.join(DIRECTORY);
    let pending = fs::read_dir(directory.join(PENDING_DIRECTORY)).is_ok_and(|mut entries| {
        entries.any(|entry| {
            entry.is_ok_and(|entry| entry.path().extension().is_some_and(|ext| ext == "pq"))
        })
    });
    if !pending || key_belongs_to_another_profile(&directory, config_dir) {
        return;
    }
    let Ok(account) = key_account(&directory) else {
        return;
    };
    warn!("Deleting the key of the storage set aside, as some of its sites were to be cleared");
    if let Err(error) = delete_key_for(&KV_STORE, keyring, &account) {
        warn!("Could not delete the key of the storage set aside: {error:?}");
    }
}

/// Open the store, with `lock` held. The lock is taken from it only when the
/// store opens, so that on failure the caller still holds it.
fn open_locked(
    keyring: &Arc<CredentialStore>,
    config_dir: &Path,
    lock: &mut Option<StoreLock>,
) -> Result<EncryptedStore, KvError> {
    let directory = config_dir.join(DIRECTORY);
    let store_path = directory.join(STORE_FILE);
    let database = EncryptedStore::open_database(&store_path)?;

    let key_path = directory.join(KEY_FILE);
    let key = match fs::read(&key_path) {
        Ok(sealed) => open_data_key(keyring, &directory, &sealed)?,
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
    // The store can be read with the key it has, so a failure to give it its
    // own is no reason to set it aside. It is tried again next time.
    if let Err(error) = claim_key(keyring, config_dir, key) {
        warn!("Could not give the store a key of its own: {error:?}");
    }

    let public_key_path = directory.join(PUBLIC_KEY_FILE);
    let public_key = public_key_for(&KV_STORE, keyring, &key_account(&directory)?)?;
    if fs::read(&public_key_path).ok().as_ref() != Some(&public_key) {
        write_private(&public_key_path, &public_key)?;
    }
    // Requests to clear sites are read while the store is open, perhaps after
    // the credential store was locked, so their keys are read now.
    let account = key_account(&directory)?;
    let mut request_keys = OpeningKeys::load(&KV_STORE, keyring, &account)?;
    if let Ok(previous) = read_key_id(&directory.join(PREVIOUS_KEY_ID_FILE)) &&
        previous != account
    {
        match OpeningKeys::load(&KV_STORE, keyring, &previous) {
            Ok(keys) => request_keys.extend(keys),
            Err(error) if error.is_transient() => request_keys.mark_incomplete(),
            // The profile it was copied from was deleted, with its key.
            Err(_) => {},
        }
    }
    Ok(EncryptedStore::new(
        database,
        store_path,
        key,
        lock.take().ok_or(JarCryptoError::Format)?,
        request_keys,
    )?)
}

/// Keeps other processes from opening the store while it is held.
pub struct StoreLock {
    _file: fs::File,
}

/// Lock the store in `directory`.
///
/// Where the file system has no locks, this fails, and local storage lasts only
/// for the session: two processes writing the store at once could ruin it,
/// and that is worse than not keeping it.
fn lock_store(directory: &Path) -> Result<StoreLock, KvError> {
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(StoreLock { _file: file }),
        Err(fs::TryLockError::WouldBlock) => Err(redb::Error::DatabaseAlreadyOpen.into()),
        Err(fs::TryLockError::Error(error)) => {
            warn!(
                "The store can't be locked ({error}), so another process could open it too. \
                 Local storage will only last for this session."
            );
            Err(error.into())
        },
    }
}

/// Open the sealed data key with the key its id names, or with the one it was
/// moving to if [`claim_key`] stopped before it was done.
fn open_data_key(
    keyring: &Arc<CredentialStore>,
    directory: &Path,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, KvError> {
    let next_path = directory.join(NEXT_KEY_ID_FILE);
    let account = match key_account(directory) {
        // The key can't be found without its id.
        Err(KvError::Key(JarCryptoError::Io(error))) if error.kind() == io::ErrorKind::NotFound => {
            return Err(JarCryptoError::MissingKey.into());
        },
        account => account?,
    };
    match open_for(&KV_STORE, keyring, &account, sealed) {
        // A `key.id.next` left is reused or removed by `claim_key`.
        Ok(key) => Ok(key),
        Err(error) if !error.is_transient() => {
            let Ok(next) = read_key_id(&next_path) else {
                return Err(error.into());
            };
            let key = open_for(&KV_STORE, keyring, &next, sealed)?;
            fs::rename(&next_path, directory.join(KEY_ID_FILE))?;
            Ok(key)
        },
        Err(error) => Err(error.into()),
    }
}

/// The profile that the store's key was last claimed for, if it is known.
fn key_owner(directory: &Path) -> Option<PathBuf> {
    fs::read_to_string(directory.join(OWNER_FILE))
        .ok()
        .map(PathBuf::from)
}

/// Whether the store in `directory` shares its key with that of the profile
/// it names as the key's owner, other than `config_dir`.
fn key_belongs_to_another_profile(directory: &Path, config_dir: &Path) -> bool {
    let Some(owner) = key_owner(directory) else {
        return false;
    };
    let here = config_dir.canonicalize().ok();
    if here.as_deref() == Some(owner.as_path()) {
        return false;
    }
    let Ok(ours) = key_account(directory) else {
        return false;
    };
    // The owner's store, and those it set aside, which keep their keys until
    // the owner is deleted.
    let set_aside_prefix = format!("{DIRECTORY}.unreadable-");
    let Ok(entries) = fs::read_dir(&owner) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        (name == DIRECTORY || name.starts_with(&set_aside_prefix)) &&
            key_account(&entry.path()).is_ok_and(|theirs| theirs == ours)
    })
}

/// Make the store's key this profile's. A copy of another profile, which still
/// has that profile's key, gets a key of its own, under a new id, with the same
/// data key sealed to it.
fn claim_key(
    keyring: &Arc<CredentialStore>,
    config_dir: &Path,
    key: &[u8; DATA_KEY_LEN],
) -> Result<(), KvError> {
    let directory = config_dir.join(DIRECTORY);
    // A path that is not Unicode can't be recorded, so copies of it keep sharing a key.
    let Some(here) = config_dir
        .canonicalize()
        .ok()
        .and_then(|here| here.to_str().map(str::to_owned))
    else {
        return Ok(());
    };
    if key_owner(&directory).is_some_and(|owner| owner.as_os_str() == here.as_str()) {
        return Ok(());
    }
    if key_belongs_to_another_profile(&directory, config_dir) {
        // Choose the new id first, so that if this stops part way, the sealed
        // key can still be opened (see `open_data_key`).
        // An id chosen by an earlier try that stopped is used again, so that
        // the key made for it is not left behind in the credential store.
        let next = match read_key_id(&directory.join(NEXT_KEY_ID_FILE)) {
            Ok(next) => next,
            Err(_) => {
                let next = uuid::Uuid::new_v4().to_string();
                write_private(&directory.join(NEXT_KEY_ID_FILE), next.as_bytes())?;
                next
            },
        };
        write_private(
            &directory.join(PREVIOUS_KEY_ID_FILE),
            key_account(&directory)?.as_bytes(),
        )?;
        let sealed = seal_for(&KV_STORE, keyring, &next, key)?;
        let opened = open_for(&KV_STORE, keyring, &next, &sealed)?;
        if opened[..] != key[..] {
            return Err(JarCryptoError::Format.into());
        }
        write_private(&directory.join(KEY_FILE), &sealed)?;
        fs::rename(
            directory.join(NEXT_KEY_ID_FILE),
            directory.join(KEY_ID_FILE),
        )?;
    } else {
        forget_next_key(keyring, &directory);
    }
    write_private(&directory.join(OWNER_FILE), here.as_bytes())?;
    Ok(())
}

/// Remove the id, and the key, that an earlier try to give the store a key of
/// its own chose, now that it needs none.
fn forget_next_key(keyring: &Arc<CredentialStore>, directory: &Path) {
    let next_path = directory.join(NEXT_KEY_ID_FILE);
    let Ok(next) = read_key_id(&next_path) else {
        return;
    };
    if key_account(directory).is_ok_and(|account| account == next) {
        return;
    }
    if let Err(error) = delete_key_for(&KV_STORE, keyring, &next) {
        warn!("Could not delete a key that is not used: {error:?}");
        return;
    }
    if let Err(error) = fs::remove_file(&next_path) {
        warn!("Could not remove {}: {error}", next_path.display());
    }
}

/// A request to clear the data of some sites, made while the store could not
/// be opened.
pub struct PendingClear {
    path: PathBuf,
    pub sites: Vec<String>,
    /// When the request was made.
    pub made: Option<std::time::SystemTime>,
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
    queue_clear_made_at(config_dir, sites, std::time::SystemTime::now())
}

/// What a request to clear sites holds.
#[derive(serde::Deserialize, serde::Serialize)]
struct ClearRequest {
    sites: Vec<String>,
    /// When it was made, in milliseconds since the Unix epoch, by the clock
    /// that the times values were set at are taken from.
    made: u64,
}

/// Like [`queue_clear`], for a request made at `made`.
#[doc(hidden)]
pub fn queue_clear_made_at(
    config_dir: &Path,
    sites: &[String],
    made: std::time::SystemTime,
) -> Result<Option<PathBuf>, KvError> {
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
    let made = made
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    let request = ClearRequest {
        sites: sites.to_vec(),
        made,
    };
    let request = serde_json::to_vec(&request).map_err(JarCryptoError::Json)?;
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
pub fn pending_clears(store: &EncryptedStore, config_dir: &Path) -> Vec<PendingClear> {
    read_pending_clears(store, config_dir, |_| false).requests
}

/// What [`read_pending_clears`] found.
#[derive(Default)]
pub struct PendingClears {
    /// The requests that were read, oldest first.
    pub requests: Vec<PendingClear>,
    /// The names of the requests that could not be read now, but may be later.
    pub kept: Vec<String>,
}

/// Like [`pending_clears`], without the requests whose file `skip` names.
pub fn read_pending_clears(
    store: &EncryptedStore,
    config_dir: &Path,
    skip: impl Fn(&Path) -> bool,
) -> PendingClears {
    let mut found = PendingClears::default();
    let directory = config_dir.join(DIRECTORY);
    let Ok(entries) = fs::read_dir(directory.join(PENDING_DIRECTORY)) else {
        return found;
    };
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
        let request = fs::read(&path)
            .map_err(JarCryptoError::from)
            .and_then(|sealed| open_with(&KV_STORE, store.request_keys(), &sealed))
            .and_then(|request| Ok(serde_json::from_slice::<ClearRequest>(&request)?));
        match request {
            Ok(request) => found.requests.push(PendingClear {
                path,
                sites: request.sites,
                made: Some(std::time::UNIX_EPOCH + std::time::Duration::from_millis(request.made)),
            }),
            Err(error)
                if error.is_transient() ||
                    (matches!(error, JarCryptoError::Decrypt) &&
                        !store.request_keys().is_complete()) =>
            {
                warn!("Keeping a request to clear storage that can't be read now: {error:?}");
                found.kept.push(pending_clear_name(&path));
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
    read_key_id(&directory.join(KEY_ID_FILE))
}

fn read_key_id(path: &Path) -> Result<String, KvError> {
    let id = fs::read(path)?;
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
/// set aside because they could not be read. It reads which keys they are from
/// the profile, so it must be called before the profile is removed. A key that
/// another profile, of which this is a copy, still has is left to it.
pub fn delete_key(keyring: &Arc<CredentialStore>, config_dir: &Path) -> Result<(), JarCryptoError> {
    let entries = match fs::read_dir(config_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            warn!(
                "{} is gone, so the key of its local storage can't be found to delete",
                config_dir.display()
            );
            return Ok(());
        },
        Err(error) => return Err(error.into()),
    };
    let set_aside_prefix = format!("{DIRECTORY}.unreadable-");
    let mut result = Ok(());
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                if result.is_ok() {
                    result = Err(error.into());
                }
                continue;
            },
        };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name != DIRECTORY && !name.starts_with(&set_aside_prefix) {
            continue;
        }
        let directory = config_dir.join(&*name);
        if key_belongs_to_another_profile(&directory, config_dir) {
            continue;
        }
        let deleted = match key_account(&directory) {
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
