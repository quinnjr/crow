/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SPIKE: a minimal client for the freedesktop Secret Service API
//! (<https://specifications.freedesktop.org/secret-service-spec/latest/>),
//! as a `keyring-core` credential store.
//!
//! The off-the-shelf Secret Service crates all depend on `num`, which
//! `deny.toml` bans, for the Diffie-Hellman session. This client only uses
//! the `plain` session algorithm: secrets cross the per-user session bus
//! unencrypted, which is the same bus that carries every other request to
//! the keyring.
//!
//! New items go in the collection behind the `default` alias, which is
//! created if the service has none, with the attributes `service`,
//! `username` and `application = "satellite"`. Existing items are found in any
//! collection and updated in place.
//!
//! Every D-Bus call has [`METHOD_TIMEOUT`], and the wait for the user to
//! answer an unlock prompt is capped at [`PROMPT_TIMEOUT`], so a missing or
//! stuck keyring cannot hang the caller.
//!
//! zbus is async-only, and `keyring-core` is synchronous, so each operation
//! runs on the calling thread under [`wait`]. That is a plain executor, not
//! `zbus::block_on`: a connection built inside `zbus::block_on` only makes
//! progress while its thread is inside that call, which would stall the
//! thread that waits for a prompt's answer, and any later use of the store
//! from another thread. A connection built anywhere else is driven by zbus's
//! own helper thread, so it works from every thread.

use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use futures::StreamExt;
use keyring_core::api::{CredentialApi, CredentialPersistence, CredentialStoreApi};
use keyring_core::{Credential, Entry, Error, Result};
use zbus::proxy::{Builder, CacheProperties};
use zbus::{Connection, ObjectPath, OwnedObjectPath, OwnedVariant, Proxy, Variant};
use zeroize::Zeroize;

pub const BUS_NAME: &str = "org.freedesktop.secrets";
pub const METHOD_TIMEOUT: Duration = Duration::from_secs(10);
pub const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const SERVICE_INTERFACE: &str = "org.freedesktop.Secret.Service";
const COLLECTION_INTERFACE: &str = "org.freedesktop.Secret.Collection";
const ITEM_INTERFACE: &str = "org.freedesktop.Secret.Item";
const SESSION_INTERFACE: &str = "org.freedesktop.Secret.Session";
const PROMPT_INTERFACE: &str = "org.freedesktop.Secret.Prompt";
const ITEM_LABEL: &str = "org.freedesktop.Secret.Item.Label";
const ITEM_ATTRIBUTES: &str = "org.freedesktop.Secret.Item.Attributes";
const COLLECTION_LABEL: &str = "org.freedesktop.Secret.Collection.Label";
const APPLICATION: &str = "satellite";
const NO_OBJECT: &str = "/";

/// The `(oayays)` secret struct: session, parameters, value, content type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

/// Run `future` to completion on the calling thread. See the module
/// documentation for why this is not `zbus::block_on`. Don't call it from
/// inside a future it runs: the executor panics when nested.
pub fn wait<F: Future>(future: F) -> F::Output {
    futures::executor::block_on(future)
}

/// Map a D-Bus error. Errors that mean "the keyring is not usable right now"
/// become [`Error::NoStorageAccess`]; the rest are platform failures.
fn dbus(error: zbus::Error) -> Error {
    let unavailable = match &error {
        zbus::Error::MethodError(name, _, _) => matches!(
            name.as_str(),
            "org.freedesktop.Secret.Error.IsLocked" |
                "org.freedesktop.Secret.Error.NoSession" |
                "org.freedesktop.Secret.Error.NoSuchObject" |
                "org.freedesktop.DBus.Error.ServiceUnknown" |
                "org.freedesktop.DBus.Error.NoReply" |
                "org.freedesktop.DBus.Error.Timeout" |
                "org.freedesktop.DBus.Error.TimedOut"
        ),
        zbus::Error::InputOutput(_) | zbus::Error::Address(_) => true,
        _ => false,
    };
    if unavailable {
        Error::NoStorageAccess(Box::new(error))
    } else {
        Error::PlatformFailure(Box::new(error))
    }
}

#[derive(Clone, Debug)]
struct Client {
    connection: Connection,
    bus_name: String,
    prompt_timeout: Duration,
}

/// A `plain` Secret Service session. It can't close itself when dropped,
/// because that would need an await, so [`Client::with_session`] closes it.
struct Session {
    path: OwnedObjectPath,
}

impl Client {
    async fn proxy(&self, path: &str, interface: &'static str) -> Result<Proxy<'static>> {
        let path = ObjectPath::try_from(path.to_owned()).map_err(dbus)?;
        Builder::new(&self.connection)
            .destination(self.bus_name.clone())
            .path(path)
            .interface(interface)
            .cache_properties(CacheProperties::No)
            .build()
            .await
            .map_err(dbus)
    }

    async fn service(&self) -> Result<Proxy<'static>> {
        self.proxy(SERVICE_PATH, SERVICE_INTERFACE).await
    }

    async fn open_session(&self) -> Result<Session> {
        let (_, path): (OwnedVariant, OwnedObjectPath) = self
            .service()
            .await?
            .call("OpenSession", &("plain", Variant::from("")))
            .await
            .map_err(|error| Error::NoStorageAccess(Box::new(error)))?;
        Ok(Session { path })
    }

    async fn close_session(&self, session: Session) {
        if let Ok(proxy) = self.proxy(session.path.as_str(), SESSION_INTERFACE).await {
            let _ = proxy.call::<_, _, ()>("Close", &()).await;
        }
    }

    /// Open a session, run `operation` with it, and close it again, whether
    /// or not `operation` succeeded.
    async fn with_session<T, F, Fut>(&self, operation: F) -> Result<T>
    where
        F: FnOnce(OwnedObjectPath) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let session = self.open_session().await?;
        let result = operation(session.path.clone()).await;
        self.close_session(session).await;
        result
    }

    /// Show `prompt` to the user if the service asked for one, and wait at
    /// most `prompt_timeout` for the answer. Returns the prompt's result.
    async fn run_prompt(&self, prompt: &ObjectPath<'_>) -> Result<Option<OwnedVariant>> {
        if prompt.as_str() == NO_OBJECT {
            return Ok(None);
        }
        let proxy = self.proxy(prompt.as_str(), PROMPT_INTERFACE).await?;
        // Subscribe before calling Prompt so the Completed signal can't be missed.
        let mut completed = proxy.receive_signal("Completed").await.map_err(dbus)?;
        // The waiting thread ends when Completed arrives (Dismiss below makes the
        // service send it). If a broken service never sends it, the thread stays
        // parked for the life of the connection: one idle thread per such prompt.
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("SecretServicePrompt".to_owned())
            .spawn(move || {
                let _ = sender.send(wait(completed.next()));
            })
            .map_err(|error| Error::PlatformFailure(Box::new(error)))?;
        proxy
            .call::<_, _, ()>("Prompt", &("",))
            .await
            .map_err(dbus)?;

        // This blocks the calling thread, which is fine: it is inside `wait`,
        // and the connection runs on zbus's thread, not this one.
        let message = match receiver.recv_timeout(self.prompt_timeout) {
            Ok(Some(message)) => message,
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Error::NoStorageAccess(
                    "the keyring prompt went away without an answer".into(),
                ));
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Dismissing also emits Completed, which ends the waiting thread.
                let _ = proxy.call::<_, _, ()>("Dismiss", &()).await;
                return Err(Error::NoStorageAccess(
                    "the keyring prompt was not answered in time".into(),
                ));
            },
        };
        let (dismissed, result): (bool, OwnedVariant) =
            message.body().deserialize().map_err(dbus)?;
        if dismissed {
            return Err(Error::NoStorageAccess(
                "the keyring prompt was dismissed".into(),
            ));
        }
        Ok(Some(result))
    }

    async fn unlock(&self, objects: Vec<OwnedObjectPath>) -> Result<()> {
        if objects.is_empty() {
            return Ok(());
        }
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = self
            .service()
            .await?
            .call("Unlock", &(objects,))
            .await
            .map_err(dbus)?;
        self.run_prompt(&prompt).await?;
        Ok(())
    }

    /// Every item matching `attributes`, in any collection, unlocking locked ones.
    async fn find(&self, attributes: &HashMap<&str, &str>) -> Result<Vec<OwnedObjectPath>> {
        let (mut unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = self
            .service()
            .await?
            .call("SearchItems", &(attributes,))
            .await
            .map_err(dbus)?;
        self.unlock(locked.clone()).await?;
        unlocked.extend(locked);
        Ok(unlocked)
    }

    /// The collection behind the `default` alias, created if there is none,
    /// and unlocked.
    async fn default_collection(&self) -> Result<OwnedObjectPath> {
        let service = self.service().await?;
        let mut collection: OwnedObjectPath = service
            .call("ReadAlias", &("default",))
            .await
            .map_err(dbus)?;
        if collection.as_str() == NO_OBJECT {
            let properties = HashMap::from([(COLLECTION_LABEL, Variant::from("Default keyring"))]);
            let (created, prompt): (OwnedObjectPath, OwnedObjectPath) = service
                .call("CreateCollection", &(properties, "default"))
                .await
                .map_err(dbus)?;
            collection = match self.run_prompt(&prompt).await? {
                Some(result) => OwnedObjectPath::try_from(result)
                    .map_err(|error| Error::PlatformFailure(Box::new(error)))?,
                None => created,
            };
            if collection.as_str() == NO_OBJECT {
                return Err(Error::NoStorageAccess(
                    "the keyring service did not create a default collection".into(),
                ));
            }
        }
        self.unlock(vec![collection.clone()]).await?;
        Ok(collection)
    }

    fn secret(&self, session: OwnedObjectPath, value: &[u8]) -> Secret {
        (
            session,
            Vec::new(),
            value.to_vec(),
            "application/octet-stream".to_owned(),
        )
    }
}

/// A `keyring-core` credential store backed by the Secret Service.
#[derive(Debug)]
pub struct Store {
    client: Client,
}

impl Store {
    /// Connect to the Secret Service on the user's session bus.
    pub fn new() -> Result<Arc<Self>> {
        let connection = wait(
            zbus::connection::Builder::session()
                .method_timeout(METHOD_TIMEOUT)
                .build(),
        )
        .map_err(|error| Error::NoStorageAccess(Box::new(error)))?;
        Self::new_with_connection(connection, BUS_NAME, PROMPT_TIMEOUT)
    }

    /// Connect to a Secret Service at `bus_name` on `connection`. Fails if
    /// no service answers there. Build `connection` outside `zbus::block_on`
    /// (see the module documentation).
    pub fn new_with_connection(
        connection: Connection,
        bus_name: &str,
        prompt_timeout: Duration,
    ) -> Result<Arc<Self>> {
        let client = Client {
            connection,
            bus_name: bus_name.to_owned(),
            prompt_timeout,
        };
        wait(client.with_session(|_| async { Ok(()) }))?;
        Ok(Arc::new(Store { client }))
    }
}

impl CredentialStoreApi for Store {
    fn vendor(&self) -> String {
        "Satellite Secret Service client (plain session)".to_owned()
    }

    fn id(&self) -> String {
        self.client.bus_name.clone()
    }

    fn build(
        &self,
        service: &str,
        user: &str,
        modifiers: Option<&HashMap<&str, &str>>,
    ) -> Result<Entry> {
        if modifiers.is_some_and(|modifiers| !modifiers.is_empty()) {
            return Err(Error::NotSupportedByStore(
                "this store takes no entry modifiers".to_owned(),
            ));
        }
        let credential: Arc<Credential> = Arc::new(Cred {
            client: self.client.clone(),
            service: service.to_owned(),
            user: user.to_owned(),
            item: None,
        });
        Ok(Entry::new_with_credential(credential))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn persistence(&self) -> CredentialPersistence {
        CredentialPersistence::UntilDelete
    }
}

/// A specifier (`item: None`) or, from [`CredentialApi::get_credential`] and
/// [`Error::Ambiguous`], a wrapper for one item.
#[derive(Debug)]
struct Cred {
    client: Client,
    service: String,
    user: String,
    item: Option<OwnedObjectPath>,
}

impl Cred {
    fn attributes(&self) -> HashMap<&str, &str> {
        HashMap::from([
            ("service", self.service.as_str()),
            ("username", self.user.as_str()),
            ("application", APPLICATION),
        ])
    }

    fn wrapper(&self, item: OwnedObjectPath) -> Arc<Credential> {
        Arc::new(Cred {
            client: self.client.clone(),
            service: self.service.clone(),
            user: self.user.clone(),
            item: Some(item),
        })
    }

    /// Map a D-Bus error from a call on an item: for a wrapper, an item that
    /// no longer exists is [`Error::NoEntry`].
    fn item_error(&self, error: zbus::Error) -> Error {
        if let (Some(_), zbus::Error::MethodError(name, _, _)) = (&self.item, &error) &&
            matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownObject" |
                    "org.freedesktop.DBus.Error.UnknownMethod" |
                    "org.freedesktop.Secret.Error.NoSuchObject"
            )
        {
            return Error::NoEntry;
        }
        dbus(error)
    }

    /// The matching items: just the wrapped one for a wrapper.
    async fn items(&self) -> Result<Vec<OwnedObjectPath>> {
        match &self.item {
            Some(item) => {
                self.client
                    .unlock(vec![item.clone()])
                    .await
                    .map_err(|error| match error {
                        Error::NoStorageAccess(_) | Error::PlatformFailure(_) => Error::NoEntry,
                        other => other,
                    })?;
                Ok(vec![item.clone()])
            },
            None => self.client.find(&self.attributes()).await,
        }
    }

    /// The one matching item, `None` if there is none, or
    /// [`Error::Ambiguous`] if there are several.
    async fn find_one(&self) -> Result<Option<OwnedObjectPath>> {
        let mut items = self.items().await?;
        match items.len() {
            0 => Ok(None),
            1 => Ok(items.pop()),
            _ => Err(Error::Ambiguous(
                items
                    .into_iter()
                    .map(|item| Entry::new_with_credential(self.wrapper(item)))
                    .collect(),
            )),
        }
    }

    /// Update `existing` in place, or create a new item in the default collection.
    async fn store_secret(&self, existing: Option<OwnedObjectPath>, secret: &Secret) -> Result<()> {
        if let Some(item) = existing {
            return self
                .client
                .proxy(item.as_str(), ITEM_INTERFACE)
                .await?
                .call::<_, _, ()>("SetSecret", &(secret,))
                .await
                .map_err(|error| self.item_error(error));
        }

        let collection = self.client.default_collection().await?;
        let properties = HashMap::from([
            (
                ITEM_LABEL,
                Variant::from(format!("Satellite cookie jar key ({})", self.user)),
            ),
            (ITEM_ATTRIBUTES, Variant::from(self.attributes())),
        ]);
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = self
            .client
            .proxy(collection.as_str(), COLLECTION_INTERFACE)
            .await?
            .call("CreateItem", &(properties, secret, true))
            .await
            .map_err(dbus)?;
        self.client.run_prompt(&prompt).await?;
        Ok(())
    }
}

impl CredentialApi for Cred {
    fn set_secret(&self, secret: &[u8]) -> Result<()> {
        wait(async {
            let existing = self.find_one().await?;
            self.client
                .with_session(|session| async {
                    let mut secret = self.client.secret(session, secret);
                    let result = self.store_secret(existing, &secret).await;
                    secret.2.zeroize();
                    result
                })
                .await
        })
    }

    fn get_secret(&self) -> Result<Vec<u8>> {
        wait(async {
            let item = self.find_one().await?.ok_or(Error::NoEntry)?;
            self.client
                .with_session(|session| async move {
                    let (_, _, value, _): Secret = self
                        .client
                        .proxy(item.as_str(), ITEM_INTERFACE)
                        .await?
                        .call("GetSecret", &(&session,))
                        .await
                        .map_err(|error| self.item_error(error))?;
                    Ok(value)
                })
                .await
        })
    }

    fn delete_credential(&self) -> Result<()> {
        wait(async {
            let item = self.find_one().await?.ok_or(Error::NoEntry)?;
            let prompt: OwnedObjectPath = self
                .client
                .proxy(item.as_str(), ITEM_INTERFACE)
                .await?
                .call("Delete", &())
                .await
                .map_err(|error| self.item_error(error))?;
            self.client.run_prompt(&prompt).await?;
            Ok(())
        })
    }

    fn get_credential(&self) -> Result<Option<Arc<Credential>>> {
        let item = wait(self.find_one())?.ok_or(Error::NoEntry)?;
        if self.item.is_some() {
            return Ok(None);
        }
        Ok(Some(self.wrapper(item)))
    }

    fn get_specifiers(&self) -> Option<(String, String)> {
        Some((self.service.clone(), self.user.clone()))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
