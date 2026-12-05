/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs the Secret Service client against a fake service on a private
//! `dbus-daemon`. The fake implements only what the client calls. It reports
//! every item as locked, so the client's unlock path always runs, and its
//! unlock prompt can accept, dismiss, or never answer.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crow::net::cookie_jar_crypto::secret_service::{BUS_NAME, Store};
use crow::net::cookie_jar_crypto::*;
use keyring_core::{CredentialStore, Entry, Error};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{ObjectServer, fdo, interface};

type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);
type ItemMap = BTreeMap<String, (HashMap<String, String>, Vec<u8>)>;

const COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
const PROMPT: &str = "/org/freedesktop/secrets/prompt/1";

fn path(path: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(path.to_owned()).unwrap()
}

fn empty() -> OwnedValue {
    Value::from("").try_to_owned().unwrap()
}

/// What the unlock prompt does when the client calls `Prompt`.
#[derive(Clone, Copy, PartialEq)]
enum PromptMode {
    None,
    Accept,
    Dismiss,
    Ignore,
}

#[derive(Default)]
struct State {
    items: Mutex<ItemMap>,
    has_default: Mutex<bool>,
    next_item: AtomicU32,
    prompts_shown: AtomicU32,
}

struct FakeService {
    state: Arc<State>,
    prompt_mode: PromptMode,
}

#[interface(name = "org.freedesktop.Secret.Service")]
impl FakeService {
    fn open_session(
        &self,
        algorithm: &str,
        _input: OwnedValue,
    ) -> fdo::Result<(OwnedValue, OwnedObjectPath)> {
        if algorithm != "plain" {
            return Err(fdo::Error::NotSupported(algorithm.to_owned()));
        }
        Ok((empty(), path("/org/freedesktop/secrets/session/1")))
    }

    fn search_items(
        &self,
        attributes: HashMap<String, String>,
    ) -> (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) {
        let locked = self
            .state
            .items
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, (item, _))| attributes.iter().all(|(k, v)| item.get(k) == Some(v)))
            .map(|(item_path, _)| path(item_path))
            .collect();
        (Vec::new(), locked)
    }

    fn unlock(&self, objects: Vec<OwnedObjectPath>) -> (Vec<OwnedObjectPath>, OwnedObjectPath) {
        if self.prompt_mode == PromptMode::None {
            (objects, path("/"))
        } else {
            (Vec::new(), path(PROMPT))
        }
    }

    fn read_alias(&self, name: &str) -> OwnedObjectPath {
        if name == "default" && *self.state.has_default.lock().unwrap() {
            path(COLLECTION)
        } else {
            path("/")
        }
    }

    async fn create_collection(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        _properties: HashMap<String, OwnedValue>,
        alias: &str,
    ) -> fdo::Result<(OwnedObjectPath, OwnedObjectPath)> {
        assert_eq!(alias, "default");
        server
            .at(
                COLLECTION,
                FakeCollection {
                    state: self.state.clone(),
                },
            )
            .await?;
        *self.state.has_default.lock().unwrap() = true;
        Ok((path(COLLECTION), path("/")))
    }
}

struct FakePrompt {
    state: Arc<State>,
    mode: PromptMode,
}

#[interface(name = "org.freedesktop.Secret.Prompt")]
impl FakePrompt {
    async fn prompt(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        _window_id: &str,
    ) -> fdo::Result<()> {
        self.state.prompts_shown.fetch_add(1, Ordering::SeqCst);
        match self.mode {
            PromptMode::Accept => Self::completed(&emitter, false, empty()).await?,
            PromptMode::Dismiss => Self::completed(&emitter, true, empty()).await?,
            PromptMode::Ignore | PromptMode::None => {},
        }
        Ok(())
    }

    async fn dismiss(&self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        Self::completed(&emitter, true, empty()).await?;
        Ok(())
    }

    #[zbus(signal)]
    async fn completed(
        emitter: &SignalEmitter<'_>,
        dismissed: bool,
        result: OwnedValue,
    ) -> zbus::Result<()>;
}

struct FakeCollection {
    state: Arc<State>,
}

#[interface(name = "org.freedesktop.Secret.Collection")]
impl FakeCollection {
    async fn create_item(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        properties: HashMap<String, OwnedValue>,
        secret: Secret,
        replace: bool,
    ) -> fdo::Result<(OwnedObjectPath, OwnedObjectPath)> {
        assert!(replace);
        let attributes: HashMap<String, String> = properties
            .get("org.freedesktop.Secret.Item.Attributes")
            .ok_or_else(|| fdo::Error::InvalidArgs("no attributes".into()))?
            .try_clone()
            .unwrap()
            .try_into()
            .map_err(|_| fdo::Error::InvalidArgs("bad attributes".into()))?;
        let n = self.state.next_item.fetch_add(1, Ordering::SeqCst);
        let item_path = format!("{COLLECTION}/{n}");
        server
            .at(
                item_path.clone(),
                FakeItem {
                    path: item_path.clone(),
                    state: self.state.clone(),
                },
            )
            .await?;
        self.state
            .items
            .lock()
            .unwrap()
            .insert(item_path.clone(), (attributes, secret.2));
        Ok((path(&item_path), path("/")))
    }
}

struct FakeItem {
    path: String,
    state: Arc<State>,
}

#[interface(name = "org.freedesktop.Secret.Item")]
impl FakeItem {
    fn get_secret(&self, session: OwnedObjectPath) -> fdo::Result<Secret> {
        let items = self.state.items.lock().unwrap();
        let (_, value) = items
            .get(&self.path)
            .ok_or_else(|| fdo::Error::UnknownObject(self.path.clone()))?;
        Ok((session, Vec::new(), value.clone(), "text/plain".to_owned()))
    }

    fn set_secret(&self, secret: Secret) -> fdo::Result<()> {
        let mut items = self.state.items.lock().unwrap();
        let (_, value) = items
            .get_mut(&self.path)
            .ok_or_else(|| fdo::Error::UnknownObject(self.path.clone()))?;
        *value = secret.2;
        Ok(())
    }

    async fn delete(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> fdo::Result<OwnedObjectPath> {
        self.state.items.lock().unwrap().remove(&self.path);
        server.remove::<FakeItem, _>(self.path.clone()).await?;
        Ok(path("/"))
    }
}

/// A private bus with the fake service on it. Kills the daemon when dropped.
struct FakeBus {
    daemon: Child,
    _service: Connection,
    address: String,
    state: Arc<State>,
}

impl Drop for FakeBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

impl FakeBus {
    /// `None` when `dbus-daemon` is not installed.
    fn start(has_default: bool, prompt_mode: PromptMode) -> Option<FakeBus> {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();

        let state = Arc::new(State::default());
        *state.has_default.lock().unwrap() = has_default;
        let mut builder = Builder::address(address.as_str())
            .unwrap()
            .name(BUS_NAME)
            .unwrap()
            .serve_at(
                "/org/freedesktop/secrets",
                FakeService {
                    state: state.clone(),
                    prompt_mode,
                },
            )
            .unwrap()
            .serve_at(
                PROMPT,
                FakePrompt {
                    state: state.clone(),
                    mode: prompt_mode,
                },
            )
            .unwrap();
        if has_default {
            builder = builder
                .serve_at(
                    COLLECTION,
                    FakeCollection {
                        state: state.clone(),
                    },
                )
                .unwrap();
        }
        let service = builder.build().unwrap();
        Some(FakeBus {
            daemon,
            _service: service,
            address,
            state,
        })
    }

    fn connection(&self) -> Connection {
        Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }

    fn store_with_prompt_timeout(&self, prompt_timeout: Duration) -> Arc<CredentialStore> {
        Store::new_with_connection(self.connection(), BUS_NAME, prompt_timeout).unwrap()
    }

    fn store(&self) -> Arc<CredentialStore> {
        self.store_with_prompt_timeout(Duration::from_secs(10))
    }

    fn item_count(&self) -> usize {
        self.state.items.lock().unwrap().len()
    }
}

macro_rules! fake_bus {
    ($has_default:expr, $mode:expr) => {
        match FakeBus::start($has_default, $mode) {
            Some(bus) => bus,
            None => {
                eprintln!("dbus-daemon not installed; skipping");
                return;
            },
        }
    };
}

#[test]
fn set_get_update_delete() {
    let bus = fake_bus!(true, PromptMode::None);
    let store = bus.store();
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();

    assert!(matches!(entry.get_secret(), Err(Error::NoEntry)));
    entry.set_secret(b"first").unwrap();
    assert_eq!(entry.get_secret().unwrap(), b"first");
    entry.set_secret(b"second").unwrap();
    assert_eq!(entry.get_secret().unwrap(), b"second");
    assert_eq!(bus.item_count(), 1, "set updates the existing item");

    let other = Entry::new_in_store(&store, "org.crow.test", "/other").unwrap();
    assert!(matches!(other.get_secret(), Err(Error::NoEntry)));

    entry.delete_credential().unwrap();
    assert!(matches!(entry.get_secret(), Err(Error::NoEntry)));
    assert!(matches!(entry.delete_credential(), Err(Error::NoEntry)));
}

#[test]
fn creates_default_collection_when_missing() {
    let bus = fake_bus!(false, PromptMode::None);
    let store = bus.store();
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();
    entry.set_secret(b"seed").unwrap();
    assert!(*bus.state.has_default.lock().unwrap());
    assert_eq!(entry.get_secret().unwrap(), b"seed");
}

#[test]
fn several_matches_are_ambiguous() {
    let bus = fake_bus!(true, PromptMode::None);
    let attributes = HashMap::from([
        ("service".to_owned(), "org.crow.test".to_owned()),
        ("username".to_owned(), "/profile".to_owned()),
        ("application".to_owned(), "crow".to_owned()),
    ]);
    {
        let mut items = bus.state.items.lock().unwrap();
        items.insert(
            format!("{COLLECTION}/a"),
            (attributes.clone(), b"a".to_vec()),
        );
        items.insert(format!("{COLLECTION}/b"), (attributes, b"b".to_vec()));
    }
    let store = bus.store();
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();
    match entry.get_secret() {
        Err(Error::Ambiguous(entries)) => assert_eq!(entries.len(), 2),
        other => panic!("expected Ambiguous, got {other:?}"),
    }
}

#[test]
fn accepted_prompt_unlocks() {
    let bus = fake_bus!(true, PromptMode::Accept);
    let store = bus.store();
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();
    entry.set_secret(b"seed").unwrap();
    assert_eq!(entry.get_secret().unwrap(), b"seed");
    assert!(bus.state.prompts_shown.load(Ordering::SeqCst) > 0);
}

#[test]
fn dismissed_prompt_is_no_storage_access() {
    let bus = fake_bus!(true, PromptMode::Dismiss);
    let store = bus.store();
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();
    assert!(matches!(
        entry.set_secret(b"seed"),
        Err(Error::NoStorageAccess(_))
    ));
}

#[test]
fn unanswered_prompt_times_out() {
    let bus = fake_bus!(true, PromptMode::Ignore);
    let store = bus.store_with_prompt_timeout(Duration::from_millis(300));
    let entry = Entry::new_in_store(&store, "org.crow.test", "/profile").unwrap();
    let start = Instant::now();
    assert!(matches!(
        entry.set_secret(b"seed"),
        Err(Error::NoStorageAccess(_))
    ));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn cookie_jar_round_trip_through_secret_service() {
    let bus = fake_bus!(true, PromptMode::None);
    let store = bus.store();
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&store), &vec![4u8, 5, 6], dir.path()).unwrap();

    let items = bus.state.items.lock().unwrap().clone();
    let (attributes, seed) = items.values().next().unwrap();
    assert_eq!(attributes["service"], KEYRING_SERVICE);
    assert_eq!(attributes["username"], keyring_account(dir.path()));
    assert_eq!(attributes["application"], "crow");
    assert_eq!(seed.len(), 64);

    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(jar, vec![4, 5, 6]);
}

#[test]
fn no_service_on_bus_is_an_error() {
    let bus = fake_bus!(true, PromptMode::None);
    assert!(
        Store::new_with_connection(
            bus.connection(),
            "org.example.nobody",
            Duration::from_secs(1)
        )
        .is_err()
    );
}

#[test]
fn duplicate_keys_still_open_the_jar() {
    let bus = fake_bus!(true, PromptMode::None);
    let store = bus.store();
    let dir = tempfile::tempdir().unwrap();
    write_jar(Some(&store), &vec![7u8], dir.path()).unwrap();

    // A second key for the same profile appears, as if another process raced us.
    {
        let mut items = bus.state.items.lock().unwrap();
        let (attributes, _) = items.values().next().unwrap().clone();
        items.insert(format!("{COLLECTION}/dup"), (attributes, vec![0xff; 64]));
    }
    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(jar, vec![7]);
    write_jar(Some(&store), &vec![8u8], dir.path()).unwrap();
    let jar: Vec<u8> = read_jar(Some(&store), dir.path()).unwrap();
    assert_eq!(jar, vec![8]);
}
