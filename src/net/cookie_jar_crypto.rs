/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SPIKE: post-quantum encryption of the cookie jar at rest.
//!
//! On-disk format of `cookie_jar.pq`:
//!
//! ```text
//! MAGIC (8) | ML-KEM-768 ciphertext (1088) | AES-256-GCM(JSON cookie jar) + tag (16)
//! ```
//!
//! Each save encapsulates a fresh shared secret to the long-term ML-KEM-768
//! encapsulation key. HKDF-SHA256 turns that secret into a one-time AES-256 key
//! and nonce. `MAGIC || kem_ciphertext` is the AEAD associated data.
//!

//! The 64-byte ML-KEM seed is kept in the operating system's credential store
//! (macOS/iOS Keychain, Windows Credential Manager, or the freedesktop Secret
//! Service on Linux and the BSDs), under service [`KEYRING_SERVICE`] with the
//! profile's config directory as the account. It never touches the disk in the
//! profile directory. Without a credential store, cookies are not persisted.
//!
//! A jar that exists but can't be read at startup is never overwritten: see
//! [`read_jar`].
//!
//! Known limitation: two processes using one profile at the same time are not
//! supported (as with the plaintext jar, the last one to exit wins).

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _};
use hkdf::Hkdf;
use keyring_core::{CredentialStore, Entry};
use log::warn;
use ml_kem::array::Array;
use ml_kem::{
    Decapsulate, DecapsulationKey, Encapsulate, EncapsulationKey, Generate, KeyExport, MlKem768,
    Seed,
};
use parking_lot::Mutex;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::Sha256;
use zeroize::Zeroizing;

#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
    ))
))]
pub mod secret_service;

const MAGIC_LEN: usize = 8;
const KEM_CIPHERTEXT_LEN: usize = 1088;
pub const KEYRING_SERVICE: &str = "org.satellite.cookie-jar";
pub const JAR_FILE: &str = "cookie_jar.pq";
pub const LEGACY_JAR_FILE: &str = "cookie_jar.json";

/// What a sealed blob is for. Each purpose has its own key in the credential
/// store and its own key derivation, so a blob sealed for one never opens as
/// another.
pub struct SealPurpose {
    /// The credential store service that holds the ML-KEM seed.
    pub keyring_service: &'static str,
    /// The first bytes of the sealed blob.
    pub magic: &'static [u8; MAGIC_LEN],
    pub hkdf_info: &'static [u8],
}

const COOKIE_JAR: SealPurpose = SealPurpose {
    keyring_service: KEYRING_SERVICE,
    magic: b"SATLPQ1\0",
    hkdf_info: b"satellite cookie jar v1",
};

/// The data key of the profile's key-value store (`crate::storage::kv`).
pub const KV_STORE: SealPurpose = SealPurpose {
    keyring_service: "org.satellite.kv-store",
    magic: b"SATLKV1\0",
    hkdf_info: b"satellite kv store data key v1",
};

/// The length of an ML-KEM-768 public (encapsulation) key.
pub const PUBLIC_KEY_LEN: usize = 1184;

#[derive(Debug)]
pub enum JarCryptoError {
    Io(std::io::Error),
    Format,
    Decrypt,
    Json(serde_json::Error),
    Keyring(keyring_core::Error),
    /// The jar exists but its key is not in the credential store.
    MissingKey,
    /// There is no credential store on this system.
    NoKeyring,
    /// The jar on disk could not be read this session and is being kept.
    Held,
}

impl From<std::io::Error> for JarCryptoError {
    fn from(error: std::io::Error) -> Self {
        JarCryptoError::Io(error)
    }
}

impl From<serde_json::Error> for JarCryptoError {
    fn from(error: serde_json::Error) -> Self {
        JarCryptoError::Json(error)
    }
}

impl From<keyring_core::Error> for JarCryptoError {
    fn from(error: keyring_core::Error) -> Self {
        JarCryptoError::Keyring(error)
    }
}

/// The platform credential store, opened once per process. `None` when the
/// platform has none or it cannot be reached (for example, no Secret Service
/// daemon on a headless Linux machine).
pub fn system_store() -> Option<Arc<CredentialStore>> {
    static STORE: OnceLock<Option<Arc<CredentialStore>>> = OnceLock::new();
    STORE
        .get_or_init(|| match open_system_store() {
            Ok(store) => Some(store),
            Err(error) => {
                warn!("No credential store for the keys of data at rest: {error}");
                None
            },
        })
        .clone()
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn open_system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "windows")]
fn open_system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
    ))
))]
fn open_system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(secret_service::Store::new()?)
}

#[cfg(not(any(unix, target_os = "windows")))]
fn open_system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Err(keyring_core::Error::NotSupportedByStore(
        "no credential store on this platform".into(),
    ))
}

#[cfg(any(target_os = "android", target_env = "ohos"))]
fn open_system_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Err(keyring_core::Error::NotSupportedByStore(
        "no credential store on this platform".into(),
    ))
}

fn key_entry(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
) -> Result<Entry, JarCryptoError> {
    Ok(Entry::new_in_store(
        store,
        purpose.keyring_service,
        account,
    )?)
}

/// The keyring account for a profile: its canonical path, or the hex of the
/// path's bytes when it is not valid Unicode, so distinct paths never share a key.
pub fn keyring_account(config_dir: &Path) -> String {
    let path = config_dir
        .canonicalize()
        .unwrap_or_else(|_| config_dir.to_path_buf());
    match path.to_str() {
        Some(path) => path.to_owned(),
        None => {
            let bytes = path.as_os_str().as_encoded_bytes();
            let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("hex:{hex}")
        },
    }
}

/// Every key the credential store holds for this profile, in a fixed order
/// (by seed bytes). Normally there is one; there are several only if the store
/// ended up with duplicate entries, for example after two processes created a
/// key at the same moment. Reading tries them all; sealing uses the first.
fn load_keys(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
) -> Result<Vec<DecapsulationKey<MlKem768>>, JarCryptoError> {
    let mut seeds: Vec<Zeroizing<Vec<u8>>> = match key_entry(purpose, store, account)?.get_secret()
    {
        Ok(bytes) => vec![Zeroizing::new(bytes)],
        Err(keyring_core::Error::NoEntry) => return Err(JarCryptoError::MissingKey),
        Err(keyring_core::Error::Ambiguous(entries)) => entries
            .iter()
            .filter_map(|entry| entry.get_secret().ok())
            .map(Zeroizing::new)
            .collect(),
        Err(error) => return Err(error.into()),
    };
    seeds.sort_by(|a, b| a[..].cmp(&b[..]));
    // Skip malformed duplicates rather than failing on them.
    let keys: Vec<_> = seeds
        .iter()
        .filter_map(|bytes| Seed::try_from(&bytes[..]).ok())
        .map(DecapsulationKey::from_seed)
        .collect();
    if keys.is_empty() {
        return Err(JarCryptoError::Keyring(
            keyring_core::Error::NoStorageAccess(
                "no usable key could be read from the keyring".into(),
            ),
        ));
    }
    Ok(keys)
}

/// The key to seal with, creating and storing one if there is none.
fn load_or_create_key(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
) -> Result<DecapsulationKey<MlKem768>, JarCryptoError> {
    let keys = match load_keys(purpose, store, account) {
        Err(JarCryptoError::MissingKey) => {
            let key = DecapsulationKey::<MlKem768>::generate();
            let seed = Zeroizing::new(key.to_seed().ok_or(JarCryptoError::Format)?);
            key_entry(purpose, store, account)?.set_secret(&seed[..])?;
            // Use what the keyring now holds, in case another process raced us.
            load_keys(purpose, store, account)?
        },
        result => result?,
    };
    keys.into_iter().next().ok_or(JarCryptoError::MissingKey)
}

/// Remove all of the profile's keys from the credential store, for when the
/// profile is deleted. Call it before removing the profile's directory: the
/// key of its local storage is found from a file in it.
pub fn delete_key(store: &Arc<CredentialStore>, config_dir: &Path) -> Result<(), JarCryptoError> {
    // Delete what can be, even after a failure.
    let cookie_jar = delete_key_for(&COOKIE_JAR, store, &keyring_account(config_dir));
    let kv_store = crate::storage::kv::delete_key(store, config_dir);
    cookie_jar.and(kv_store)
}

/// Remove the key for `purpose` under `account` from the credential store.
pub fn delete_key_for(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
) -> Result<(), JarCryptoError> {
    match key_entry(purpose, store, account)?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Write `bytes` to `path` atomically, readable only by the owner on Unix.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|error| error.error)?;
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

/// Derive a one-time AES-256-GCM key and nonce from an ML-KEM shared secret.
fn derive(purpose: &SealPurpose, shared: &[u8]) -> (Aes256Gcm, Zeroizing<[u8; 44]>) {
    let mut okm = Zeroizing::new([0u8; 44]);
    Hkdf::<Sha256>::new(Some(purpose.magic), shared)
        .expand(purpose.hkdf_info, &mut okm[..])
        .expect("44 bytes is a valid HKDF-SHA256 output length");
    let cipher = Aes256Gcm::new_from_slice(&okm[..32]).expect("32-byte AES-256 key");
    (cipher, okm)
}

pub fn seal(
    store: &Arc<CredentialStore>,
    config_dir: &Path,
    plaintext: &[u8],
) -> Result<Vec<u8>, JarCryptoError> {
    seal_for(&COOKIE_JAR, store, &keyring_account(config_dir), plaintext)
}

/// Seal `plaintext` to the key for `purpose` under `account` in the credential
/// store, creating the key if there is none.
pub fn seal_for(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, JarCryptoError> {
    let key = load_or_create_key(purpose, store, account)?;
    seal_with(purpose, key.encapsulation_key(), plaintext)
}

/// The public half of the key for `purpose` under `account`, creating the key if
/// there is none. With it, [`seal_to_public_key`] can seal without the
/// credential store.
pub fn public_key_for(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
) -> Result<Vec<u8>, JarCryptoError> {
    let key = load_or_create_key(purpose, store, account)?;
    Ok(key.encapsulation_key().to_bytes().to_vec())
}

/// Seal `plaintext` to a public key from [`public_key_for`], so that
/// [`open_for`] opens it.
pub fn seal_to_public_key(
    purpose: &SealPurpose,
    public_key: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, JarCryptoError> {
    let public_key = Array::try_from(public_key).map_err(|_| JarCryptoError::Format)?;
    let public_key = EncapsulationKey::new(&public_key).map_err(|_| JarCryptoError::Format)?;
    seal_with(purpose, &public_key, plaintext)
}

fn seal_with(
    purpose: &SealPurpose,
    public_key: &EncapsulationKey<MlKem768>,
    plaintext: &[u8],
) -> Result<Vec<u8>, JarCryptoError> {
    let (kem_ciphertext, shared) = public_key.encapsulate();
    let shared = Zeroizing::new(shared);
    let (cipher, okm) = derive(purpose, &shared);

    let mut header = Vec::with_capacity(MAGIC_LEN + KEM_CIPHERTEXT_LEN);
    header.extend_from_slice(purpose.magic);
    header.extend_from_slice(&kem_ciphertext);

    let nonce = Array::try_from(&okm[32..]).map_err(|_| JarCryptoError::Format)?;
    let body = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &header,
            },
        )
        .map_err(|_| JarCryptoError::Decrypt)?;

    let mut out = header;
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn open(
    store: &Arc<CredentialStore>,
    config_dir: &Path,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, JarCryptoError> {
    open_for(&COOKIE_JAR, store, &keyring_account(config_dir), sealed)
}

/// Open a blob that [`seal_for`] made for the same purpose and account.
pub fn open_for(
    purpose: &SealPurpose,
    store: &Arc<CredentialStore>,
    account: &str,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, JarCryptoError> {
    open_with(
        purpose,
        &OpeningKeys::load(purpose, store, account)?,
        sealed,
    )
}

/// The private keys for a purpose and account, read from the credential store
/// once, to open many blobs without going back to it.
pub struct OpeningKeys {
    keys: Vec<DecapsulationKey<MlKem768>>,
    /// Whether some keys that may have been needed could not be read.
    incomplete: bool,
}

impl OpeningKeys {
    /// Read the keys for `purpose` under `account` from the credential store.
    pub fn load(
        purpose: &SealPurpose,
        store: &Arc<CredentialStore>,
        account: &str,
    ) -> Result<Self, JarCryptoError> {
        Ok(Self {
            keys: load_keys(purpose, store, account)?,
            incomplete: false,
        })
    }

    /// Also try `other`'s keys.
    pub fn extend(&mut self, other: OpeningKeys) {
        self.keys.extend(other.keys);
        self.incomplete |= other.incomplete;
    }

    /// Record that some keys that may be needed could not be read now, so that
    /// what they fail to open may open later.
    pub fn mark_incomplete(&mut self) {
        self.incomplete = true;
    }

    /// Whether all the keys that may be needed were read.
    pub fn is_complete(&self) -> bool {
        !self.incomplete
    }
}

/// Open a blob that [`seal_for`] made for the same purpose, with keys that
/// were read before.
pub fn open_with(
    purpose: &SealPurpose,
    keys: &OpeningKeys,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, JarCryptoError> {
    let header_len = MAGIC_LEN + KEM_CIPHERTEXT_LEN;
    if sealed.len() < header_len || &sealed[..MAGIC_LEN] != purpose.magic {
        return Err(JarCryptoError::Format);
    }
    let (header, body) = sealed.split_at(header_len);
    for key in &keys.keys {
        let shared = Zeroizing::new(
            key.decapsulate_slice(&header[MAGIC_LEN..])
                .map_err(|_| JarCryptoError::Format)?,
        );
        let (cipher, okm) = derive(purpose, &shared);
        let nonce = Array::try_from(&okm[32..]).map_err(|_| JarCryptoError::Format)?;
        if let Ok(plaintext) = cipher.decrypt(
            &nonce,
            Payload {
                msg: body,
                aad: header,
            },
        ) {
            return Ok(Zeroizing::new(plaintext));
        }
    }
    Err(JarCryptoError::Decrypt)
}

/// Profiles whose jar exists but could not be read this session for a reason
/// that may go away (no keyring yet, prompt dismissed, D-Bus timeout). Their
/// jar stays in place and is not overwritten at exit.
fn held_jars() -> &'static Mutex<HashSet<PathBuf>> {
    static HELD: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    HELD.get_or_init(Default::default)
}

impl JarCryptoError {
    /// Whether retrying in a later session could succeed.
    pub(crate) fn is_transient(&self) -> bool {
        match self {
            JarCryptoError::NoKeyring | JarCryptoError::Keyring(_) | JarCryptoError::Io(_) => true,
            JarCryptoError::MissingKey |
            JarCryptoError::Decrypt |
            JarCryptoError::Format |
            JarCryptoError::Json(_) |
            JarCryptoError::Held => false,
        }
    }
}

/// Read the encrypted jar, falling back to (and migrating from) the legacy
/// plaintext `cookie_jar.json`.
///
/// If the jar exists but can't be read, nothing is lost:
/// - for a reason that may go away (no keyring, keyring locked, D-Bus error),
///   the jar stays in place and [`write_jar`] won't touch it this session;
/// - for a permanent one (no key for it, failed decryption, corrupt file), it
///   is moved aside to `cookie_jar.pq.unreadable-*` and a new jar starts.
pub fn read_jar<T: DeserializeOwned>(
    store: Option<&Arc<CredentialStore>>,
    config_dir: &Path,
) -> Option<T> {
    let path = config_dir.join(JAR_FILE);
    let result = fs::read(&path)
        .map_err(JarCryptoError::from)
        .and_then(|sealed| {
            let store = store.ok_or(JarCryptoError::NoKeyring)?;
            let json = open(store, config_dir, &sealed)?;
            Ok(serde_json::from_slice(&json)?)
        });
    match result {
        Ok(jar) => {
            held_jars().lock().remove(config_dir);
            Some(jar)
        },
        Err(JarCryptoError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            held_jars().lock().remove(config_dir);
            crate::base::read_json_from_file(config_dir, LEGACY_JAR_FILE).ok()
        },
        Err(error) if error.is_transient() => {
            warn!(
                "Could not read the cookie jar ({error:?}); keeping it, and not saving \
                 this session's cookies"
            );
            held_jars().lock().insert(config_dir.to_path_buf());
            None
        },
        Err(error) => {
            warn!("The cookie jar can't be read ({error:?}); moving it aside");
            set_aside(&path);
            held_jars().lock().remove(config_dir);
            None
        },
    }
}

/// Rename an unreadable jar, or other file or directory, to a unique
/// `<name>.unreadable-<time>-<pid>`.
pub(crate) fn set_aside(path: &Path) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let mut aside = path.as_os_str().to_owned();
    aside.push(format!(
        ".unreadable-{}{:09}-{}",
        now.as_secs(),
        now.subsec_nanos(),
        std::process::id()
    ));
    if Path::new(&aside).exists() {
        warn!("Not moving the unreadable data: {aside:?} exists");
        return;
    }
    match fs::rename(path, &aside) {
        Ok(()) => warn!(
            "Moved the unreadable data to {}",
            Path::new(&aside).display()
        ),
        Err(error) => warn!("Could not move the unreadable data aside: {error}"),
    }
}

/// Encrypt and write the jar, then remove any legacy plaintext copy.
///
/// - If [`read_jar`] had to leave an existing jar unread this session, nothing
///   is written ([`JarCryptoError::Held`]), so that jar survives.
/// - If the jar can't be written, the plaintext copy is kept.
/// - Without a credential store, nothing is written and the plaintext copy is
///   removed: cookies then last only for the session.
pub fn write_jar<T: Serialize>(
    store: Option<&Arc<CredentialStore>>,
    jar: &T,
    config_dir: &Path,
) -> Result<(), JarCryptoError> {
    if held_jars().lock().contains(config_dir) {
        return Err(JarCryptoError::Held);
    }
    let result = match store {
        Some(store) => {
            let json = Zeroizing::new(serde_json::to_vec(jar)?);
            let mut sealed = seal(store, config_dir, &json)?;
            // If another process replaced the key since we sealed, seal again
            // so the file on disk opens with what the keyring holds.
            if open(store, config_dir, &sealed).is_err() {
                sealed = seal(store, config_dir, &json)?;
            }
            write_private(&config_dir.join(JAR_FILE), &sealed)?;
            Ok(())
        },
        None => Err(JarCryptoError::NoKeyring),
    };
    match fs::remove_file(config_dir.join(LEGACY_JAR_FILE)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => result,
    }
}
