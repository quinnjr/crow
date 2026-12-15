/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use keyring_core::CredentialStore;
use satellite::base::generic_channel as base_channel;
use satellite::base::generic_channel::GenericSend;
use satellite::base::id::TEST_WEBVIEW_ID;
use satellite::profile::mem as profile_mem;
use satellite::storage::kv::OpenKeyring;
use satellite::storage::new_storage_threads_with_keyring;
use satellite::storage_traits::StorageThreads;
use satellite::storage_traits::webstorage_thread::{WebStorageThreadMsg, WebStorageType};
use satellite::url::{ImmutableOrigin, ServoUrl};
use tempfile::TempDir;

use crate::kv::keyring;

pub(crate) struct WebStorageTest {
    tmp_dir: Option<TempDir>,
    threads: StorageThreads,
}

impl WebStorageTest {
    pub(crate) fn new() -> Self {
        let tmp_dir = tempfile::tempdir().unwrap();
        let config_dir = tmp_dir.path().to_path_buf();
        let mem_profiler_chan = profile_mem::Profiler::create();
        let threads =
            new_storage_threads_with_keyring(mem_profiler_chan, Some(config_dir), false, keyring);

        Self {
            tmp_dir: Some(tmp_dir),
            threads: threads.1,
        }
    }

    pub(crate) fn new_in_memory() -> Self {
        let mem_profiler_chan = profile_mem::Profiler::create();
        let threads = new_storage_threads_with_keyring(mem_profiler_chan, None, false, keyring);

        Self {
            tmp_dir: None,
            threads: threads.1,
        }
    }

    pub(crate) fn restart(self) -> Self {
        self.restart_with_keyring(keyring)
    }

    pub(crate) fn restart_with_keyring(mut self, open_keyring: OpenKeyring) -> Self {
        let tmp_dir = self.tmp_dir.take();
        let config_dir = tmp_dir.as_ref().map(|d| d.path().to_path_buf());
        let mem_profiler_chan = profile_mem::Profiler::create();
        let threads =
            new_storage_threads_with_keyring(mem_profiler_chan, config_dir, false, open_keyring);

        Self {
            tmp_dir,
            threads: threads.1,
        }
    }

    pub(crate) fn threads(&self) -> StorageThreads {
        self.threads.clone()
    }

    pub(crate) fn length(&self, storage_type: WebStorageType, origin: &ImmutableOrigin) -> usize {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Length(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn key(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        index: u32,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Key(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                index,
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn keys(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
    ) -> Vec<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Keys(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn get_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::GetItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn set_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
        value: &str,
    ) -> Result<(bool, Option<String>), ()> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::SetItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
                value.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn remove_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::RemoveItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn clear(&self, storage_type: WebStorageType, origin: &ImmutableOrigin) -> bool {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Clear(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    /// Gracefully shut down the webstorage thread to avoid dangling threads in tests.
    fn shutdown(&self) {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Exit(sender))
            .expect("failed to send Exit");
        // Wait for acknowledgement so the thread terminates before the test ends.
        let _ = receiver.recv();
    }
}

impl Drop for WebStorageTest {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[test]
fn set_and_get_item() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let result = test.set_item(WebStorageType::Local, &url.origin(), "foo", "bar");
    assert_eq!(result, Ok((true, None)));

    // Retrieve the value.
    let result = test.get_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("bar".into()));
}

#[test]
fn set_and_get_item_in_memory() {
    let test = WebStorageTest::new_in_memory();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let result = test.set_item(WebStorageType::Local, &url.origin(), "foo", "bar");
    assert_eq!(result, Ok((true, None)));

    // Retrieve the value.
    let result = test.get_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("bar".into()));
}

#[test]
fn length_key_and_keys() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Insert two items.
    for (k, v) in [("foo", "v1"), ("bar", "v2")] {
        let _ = test.set_item(WebStorageType::Local, &url.origin(), k, v);
    }

    // Verify length.
    let result = test.length(WebStorageType::Local, &url.origin());
    assert_eq!(result, 2);

    // Verify key(0) returns one of the inserted keys.
    let result = test.key(WebStorageType::Local, &url.origin(), 0);
    let key0 = result.unwrap();
    assert!(key0 == "foo" || key0 == "bar");

    // Verify keys vector contains both keys.
    let result = test.keys(WebStorageType::Local, &url.origin());
    assert_eq!(result.len(), 2);
    assert!(result.contains(&"foo".to_string()));
    assert!(result.contains(&"bar".to_string()));
}

#[test]
fn remove_item_and_clear() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Insert items.
    for (k, v) in [("foo", "v1"), ("bar", "v2")] {
        let _ = test.set_item(WebStorageType::Local, &url.origin(), k, v);
    }

    // Remove one item and verify old value is returned.
    let result = test.remove_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("v1".into()));

    // Removing again should return None.
    let result = test.remove_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, None);

    // Clear storage and verify it reported change.
    let result = test.clear(WebStorageType::Local, &url.origin());
    assert!(result);

    // Length should now be zero.
    let result = test.length(WebStorageType::Local, &url.origin());
    assert_eq!(result, 0);
}

fn test_origin_descriptors(
    test: WebStorageTest,
    storage_type: WebStorageType,
    survives_restart: bool,
) {
    let threads = test.threads();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let _ = test.set_item(storage_type, &url.origin(), "foo", "bar");

    // Verify descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert_eq!(descriptors.len(), 1);
    assert_eq!(descriptors[0].name, "https://example.com");

    // Restart storage threads.
    let test = test.restart();
    let threads = test.threads();

    // There should still be descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    if survives_restart {
        assert_eq!(descriptors.len(), 1);
        assert_eq!(descriptors[0].name, "https://example.com");
    } else {
        assert!(descriptors.is_empty());
    }
}

#[test]
fn origin_descriptors_session() {
    let test = WebStorageTest::new();
    test_origin_descriptors(
        test,
        WebStorageType::Session,
        /* survives_restart */ false,
    );
}

#[test]
fn origin_descriptors_local() {
    let test = WebStorageTest::new();
    test_origin_descriptors(
        test,
        WebStorageType::Local,
        /* survives_restart */ true,
    );
}

fn test_clear_data_for_sites(test: WebStorageTest, storage_type: WebStorageType) {
    let threads = test.threads();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let _ = test.set_item(storage_type, &url.origin(), "foo", "bar");

    // Verify length.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 1);

    // Verify descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert_eq!(descriptors.len(), 1);

    // Clear site.
    threads.clear_webstorage_for_sites(storage_type, &["example.com"]);

    // Length should now be zero.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 0);

    // There should now be no descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert!(descriptors.is_empty());

    // Restart storage threads.
    let test = test.restart();
    let threads = test.threads();

    // Length should still be zero.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 0);

    // There should still be no descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert!(descriptors.is_empty());

    // Set a different value.
    let _ = test.set_item(storage_type, &url.origin(), "foo2", "bar2");

    // Verify the original value doesn't exist.
    let result = test.get_item(storage_type, &url.origin(), "foo");
    assert_eq!(result, None);
}

#[test]
fn clear_data_for_sites_session() {
    let test = WebStorageTest::new();
    test_clear_data_for_sites(test, WebStorageType::Session);
}

#[test]
fn clear_data_for_sites_local() {
    let test = WebStorageTest::new();
    test_clear_data_for_sites(test, WebStorageType::Local);
}

#[test]
fn clear_data_for_sites_local_in_memory() {
    let test = WebStorageTest::new_in_memory();
    test_clear_data_for_sites(test, WebStorageType::Local);
}

#[test]
fn no_storage_type_conflict() {
    // Ensures that editing session storage does not affect local storage and vice versa.
    let mut test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();
    test.set_item(WebStorageType::Local, &url.origin(), "key", "local_value")
        .unwrap();
    // Set session storage item.
    test.set_item(
        WebStorageType::Session,
        &url.origin(),
        "key",
        "session_value",
    )
    .unwrap();
    // Shutdown threads to ensure data is cleared from session storage and local storage is loaded from disk
    test = test.restart();
    let result = test.get_item(WebStorageType::Local, &url.origin(), "key");
    assert_eq!(result, Some("local_value".into()));
    // Get session storage item.
    let result = test.get_item(WebStorageType::Session, &url.origin(), "key");
    assert_eq!(result, None);
}

#[test]
fn changes_survive_restart() {
    let mut test = WebStorageTest::new();
    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    let other = ServoUrl::parse("https://other.example").unwrap().origin();
    for origin in [&origin, &other] {
        for (key, value) in [("kept", "1"), ("replaced", "old"), ("removed", "3")] {
            test.set_item(WebStorageType::Local, origin, key, value)
                .unwrap();
        }
    }
    let result = test.set_item(WebStorageType::Local, &origin, "replaced", "new");
    assert_eq!(result, Ok((true, Some("old".into()))));
    test.remove_item(WebStorageType::Local, &origin, "removed");

    test = test.restart();
    assert_eq!(
        test.keys(WebStorageType::Local, &origin),
        ["kept", "replaced"]
    );
    let value = test.get_item(WebStorageType::Local, &origin, "replaced");
    assert_eq!(value, Some("new".into()));
    assert!(test.clear(WebStorageType::Local, &origin));

    test = test.restart();
    assert_eq!(test.length(WebStorageType::Local, &origin), 0);
    assert_eq!(test.length(WebStorageType::Local, &other), 3);
}

#[test]
fn private_threads_leave_nothing_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let (private, _public) = new_storage_threads_with_keyring(
        profile_mem::Profiler::create(),
        Some(dir.path().to_path_buf()),
        false,
        keyring,
    );
    let test = WebStorageTest {
        tmp_dir: None,
        threads: private,
    };
    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "foo", "bar")
        .unwrap();
    assert_eq!(test.length(WebStorageType::Local, &origin), 1);
    drop(test);
    assert!(!dir.path().join("kv").exists());
}

#[test]
fn reading_does_not_record_the_origin() {
    let mut test = WebStorageTest::new();
    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    assert_eq!(test.length(WebStorageType::Local, &origin), 0);
    assert_eq!(test.get_item(WebStorageType::Local, &origin, "foo"), None);
    assert!(
        test.threads()
            .webstorage_origins(WebStorageType::Local)
            .is_empty()
    );

    test = test.restart();
    assert!(
        test.threads()
            .webstorage_origins(WebStorageType::Local)
            .is_empty()
    );
}

#[test]
fn temporary_storage_leaves_nothing_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let (_private, public) = new_storage_threads_with_keyring(
        profile_mem::Profiler::create(),
        Some(dir.path().to_path_buf()),
        true,
        keyring,
    );
    let test = WebStorageTest {
        tmp_dir: None,
        threads: public,
    };
    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "foo", "bar")
        .unwrap();
    assert_eq!(test.length(WebStorageType::Local, &origin), 1);
    drop(test);
    assert!(!dir.path().join("kv").exists());
}

fn no_keyring() -> Option<Arc<CredentialStore>> {
    None
}

#[test]
fn clearing_sites_without_the_keyring_takes_effect_later() {
    let mut test = WebStorageTest::new();
    let cleared = ServoUrl::parse("https://cleared.example").unwrap().origin();
    let kept = ServoUrl::parse("https://kept.example").unwrap().origin();
    for origin in [&cleared, &kept] {
        test.set_item(WebStorageType::Local, origin, "foo", "bar")
            .unwrap();
    }

    // The keyring is not available in this session, so the store can't be read.
    test = test.restart_with_keyring(no_keyring);
    assert_eq!(test.length(WebStorageType::Local, &cleared), 0);
    test.threads()
        .clear_webstorage_for_sites(WebStorageType::Local, &["cleared.example"]);

    test = test.restart();
    assert_eq!(test.length(WebStorageType::Local, &cleared), 0);
    assert_eq!(test.length(WebStorageType::Local, &kept), 1);
    let origins: Vec<_> = test
        .threads()
        .webstorage_origins(WebStorageType::Local)
        .into_iter()
        .map(|origin| origin.name)
        .collect();
    assert_eq!(origins, ["https://kept.example"]);

    // The request is carried out once.
    test.set_item(WebStorageType::Local, &cleared, "foo", "new")
        .unwrap();
    test = test.restart();
    assert_eq!(test.length(WebStorageType::Local, &cleared), 1);
}

#[test]
fn clearing_sites_removes_them_from_the_old_plaintext_files() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let namespace = uuid::Uuid::from_bytes([
        0x37, 0x9e, 0x56, 0xb0, 0x1a, 0x76, 0x44, 0xc5, 0xa4, 0xdb, 0xe2, 0x18, 0xc5, 0xc8, 0xa3,
        0x5d,
    ]);
    let directory = |origin: &str| {
        config_dir
            .join("webstorage")
            .join(uuid::Uuid::new_v5(&namespace, origin.as_bytes()).to_string())
    };
    for origin in ["https://cleared.example", "https://kept.example"] {
        std::fs::create_dir_all(directory(origin)).unwrap();
        std::fs::write(directory(origin).join("webstorage.sqlite"), b"plaintext").unwrap();
    }
    std::fs::write(
        config_dir.join("localstorage.json"),
        r#"{"origin_descriptors": {
            "https://cleared.example": {"name": "https://cleared.example"},
            "https://kept.example": {"name": "https://kept.example"}
        }}"#,
    )
    .unwrap();

    test.threads()
        .clear_webstorage_for_sites(WebStorageType::Local, &["cleared.example"]);
    assert!(!directory("https://cleared.example").exists());
    assert!(directory("https://kept.example").exists());
    let origins = std::fs::read_to_string(config_dir.join("localstorage.json")).unwrap();
    assert!(!origins.contains("cleared.example"));
    assert!(origins.contains("kept.example"));

    test.threads()
        .clear_webstorage_for_sites(WebStorageType::Local, &["kept.example"]);
    assert!(!config_dir.join("localstorage.json").exists());
}

#[test]
fn clearing_sites_from_another_process_takes_effect_at_once() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let origin = ServoUrl::parse("https://cleared.example").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "old", "1")
        .unwrap();

    // What a process that can't open the store does when the site is cleared.
    assert!(
        satellite::storage::kv::queue_clear(&config_dir, &["cleared.example".to_owned()])
            .unwrap()
            .is_some()
    );
    assert_eq!(test.length(WebStorageType::Local, &origin), 0);

    // Writes after the request are kept.
    test.set_item(WebStorageType::Local, &origin, "new", "2")
        .unwrap();
    let test = test.restart();
    assert_eq!(test.keys(WebStorageType::Local, &origin), ["new"]);
}

#[test]
fn clearing_sites_ignores_damaged_old_origins() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    std::fs::write(
        config_dir.join("localstorage.json"),
        r#"{"origin_descriptors": {
            "not a url": {"name": "not a url"},
            "https://cleared.example": {"name": "https://cleared.example"}
        }}"#,
    )
    .unwrap();
    test.threads()
        .clear_webstorage_for_sites(WebStorageType::Local, &["cleared.example"]);
    let origins = std::fs::read_to_string(config_dir.join("localstorage.json")).unwrap();
    assert!(!origins.contains("cleared.example"));
    assert!(origins.contains("not a url"));
    // The thread is still working.
    let origin = ServoUrl::parse("https://other.example").unwrap().origin();
    assert_eq!(test.length(WebStorageType::Local, &origin), 0);
}

#[test]
fn clearing_sites_in_a_temporary_session_clears_the_profile() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let origin = ServoUrl::parse("https://cleared.example").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "foo", "bar")
        .unwrap();
    let mut test = test.restart();
    let tmp_dir = test.tmp_dir.take();

    let (_private, public) = new_storage_threads_with_keyring(
        profile_mem::Profiler::create(),
        Some(config_dir),
        true,
        keyring,
    );
    let temporary = WebStorageTest {
        tmp_dir: None,
        threads: public,
    };
    temporary
        .threads()
        .clear_webstorage_for_sites(WebStorageType::Local, &["cleared.example"]);
    drop(temporary);

    test.tmp_dir = tmp_dir;
    let test = test.restart();
    assert_eq!(test.length(WebStorageType::Local, &origin), 0);
}

#[test]
fn clearing_sites_from_another_process_in_the_same_clock_step_takes_effect() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let pending = config_dir.join("kv/pending");
    let first = ServoUrl::parse("https://first.example").unwrap().origin();
    let second = ServoUrl::parse("https://second.example").unwrap().origin();
    for origin in [&first, &second] {
        test.set_item(WebStorageType::Local, origin, "foo", "bar")
            .unwrap();
    }

    assert!(
        satellite::storage::kv::queue_clear(&config_dir, &["first.example".to_owned()])
            .unwrap()
            .is_some()
    );
    assert_eq!(test.length(WebStorageType::Local, &first), 0);
    let seen = std::fs::metadata(&pending).unwrap().modified().unwrap();

    // The second request leaves the time the directory changed as it was.
    assert!(
        satellite::storage::kv::queue_clear(&config_dir, &["second.example".to_owned()])
            .unwrap()
            .is_some()
    );
    std::fs::File::open(&pending)
        .unwrap()
        .set_modified(seen)
        .unwrap();
    assert_eq!(test.length(WebStorageType::Local, &second), 0);
}

#[cfg(unix)]
#[test]
fn a_clear_whose_request_can_not_be_removed_is_not_carried_out_again() {
    use std::os::unix::fs::PermissionsExt;

    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let origin = ServoUrl::parse("https://cleared.example").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "old", "1")
        .unwrap();
    let path = satellite::storage::kv::queue_clear(&config_dir, &["cleared.example".to_owned()])
        .unwrap()
        .unwrap();
    let pending = path.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&pending, std::fs::Permissions::from_mode(0o500)).unwrap();

    assert_eq!(test.length(WebStorageType::Local, &origin), 0);
    test.set_item(WebStorageType::Local, &origin, "new", "2")
        .unwrap();
    let test = test.restart();
    let keys = test.keys(WebStorageType::Local, &origin);
    std::fs::set_permissions(&pending, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(path.exists());
    assert_eq!(keys, ["new"]);

    // Once it can be, the request is removed.
    let test = test.restart();
    assert_eq!(test.keys(WebStorageType::Local, &origin), ["new"]);
    assert!(!path.exists());
}

#[test]
fn a_late_clear_keeps_what_was_set_after_it_was_made() {
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let origin = ServoUrl::parse("https://cleared.example").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "old", "1")
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let made = std::time::SystemTime::now();
    std::thread::sleep(std::time::Duration::from_millis(50));
    test.set_item(WebStorageType::Local, &origin, "new", "2")
        .unwrap();
    let test = test.restart();

    // A request made between the two, carried out only now.
    satellite::storage::kv::queue_clear_made_at(&config_dir, &["cleared.example".to_owned()], made)
        .unwrap()
        .unwrap();
    assert_eq!(test.keys(WebStorageType::Local, &origin), ["new"]);
    assert_eq!(
        test.get_item(WebStorageType::Local, &origin, "new"),
        Some("2".to_owned())
    );
}

static KEYRING_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn keyring_when_ready() -> Option<Arc<CredentialStore>> {
    if KEYRING_READY.load(std::sync::atomic::Ordering::SeqCst) {
        keyring()
    } else {
        None
    }
}

#[test]
fn local_storage_is_kept_once_the_keyring_is_ready() {
    satellite::storage::set_reopen_delay(std::time::Duration::from_millis(10));
    let test = WebStorageTest::new();
    let config_dir = test.tmp_dir.as_ref().unwrap().path().to_path_buf();
    let origin = ServoUrl::parse("https://example.com").unwrap().origin();
    test.set_item(WebStorageType::Local, &origin, "before", "1")
        .unwrap();
    let test = test.restart_with_keyring(keyring_when_ready);
    test.set_item(WebStorageType::Local, &origin, "meanwhile", "2")
        .unwrap();
    assert_eq!(test.keys(WebStorageType::Local, &origin), ["meanwhile"]);

    KEYRING_READY.store(true, std::sync::atomic::Ordering::SeqCst);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while test.length(WebStorageType::Local, &origin) != 2 {
        assert!(
            std::time::Instant::now() < deadline,
            "the store was not opened"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let test = test.restart();
    assert_eq!(
        test.keys(WebStorageType::Local, &origin),
        ["before", "meanwhile"]
    );
    assert!(config_dir.join("kv").exists());
}

#[test]
fn origins_used_before_the_store_opened_are_listed() {
    satellite::storage::set_reopen_delay(std::time::Duration::from_millis(10));
    let test = WebStorageTest::new();
    let saved = ServoUrl::parse("https://saved.example").unwrap().origin();
    let later = ServoUrl::parse("https://later.example").unwrap().origin();
    test.set_item(WebStorageType::Local, &saved, "foo", "bar")
        .unwrap();
    let test = test.restart_with_keyring(keyring_when_ready);
    // Only removals of it are left to save when the store opens.
    test.set_item(WebStorageType::Local, &later, "a", "1")
        .unwrap();
    test.remove_item(WebStorageType::Local, &later, "a");

    KEYRING_READY.store(true, std::sync::atomic::Ordering::SeqCst);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while test.length(WebStorageType::Local, &saved) != 1 {
        assert!(
            std::time::Instant::now() < deadline,
            "the store was not opened"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    test.set_item(WebStorageType::Local, &later, "b", "2")
        .unwrap();

    let test = test.restart();
    let mut names: Vec<String> = test
        .threads()
        .webstorage_origins(WebStorageType::Local)
        .into_iter()
        .map(|descriptor| descriptor.name)
        .collect();
    names.sort();
    assert_eq!(names, ["https://later.example", "https://saved.example"]);
}
