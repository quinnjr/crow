/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod common;

use std::sync::{Arc, Mutex};

use satellite::ExtensionInstallError;

use crate::common::ServoTest;

/// A CRX3 package signed with a throwaway RSA key. Its one rule blocks
/// `||ads.example^`.
const FIXTURE: &[u8] = include_bytes!("../../extensions/tests/fixture.crx");
const FIXTURE_ID: &str = "aocoemojbdbahfipaofijnkkicogcjia";

#[test]
fn test_install_crx_lists_and_uninstalls() {
    let servo_test = ServoTest::new();
    let manager = servo_test.servo().extension_manager();
    assert!(manager.installed().is_empty());

    let summary = manager.install_crx(FIXTURE).unwrap();
    assert_eq!(summary.chrome_id.as_deref(), Some(FIXTURE_ID));
    assert_eq!(summary.name, "Fixture Blocker");
    assert_eq!(summary.version, "1.2.3");
    assert_eq!(summary.rule_count, 1);

    // Installing again replaces the extension rather than adding another.
    let again = manager.install_crx(FIXTURE).unwrap();
    assert_eq!(again.id, summary.id);
    assert_eq!(manager.installed().len(), 1);

    assert!(manager.uninstall(FIXTURE_ID));
    assert!(!manager.uninstall(FIXTURE_ID));
    assert!(manager.installed().is_empty());
}

#[test]
fn test_install_crx_rejects_tampered_package() {
    let servo_test = ServoTest::new();
    let mut tampered = FIXTURE.to_vec();
    let last = tampered.len() - 30;
    tampered[last] ^= 1;
    let result = servo_test
        .servo()
        .extension_manager()
        .install_crx(&tampered);
    assert!(matches!(result, Err(ExtensionInstallError::Package(_))));
    assert!(
        servo_test
            .servo()
            .extension_manager()
            .installed()
            .is_empty()
    );
}

#[test]
fn test_install_from_store_rejects_bad_ids() {
    let servo_test = ServoTest::new();
    let (sender, receiver) = std::sync::mpsc::channel();
    servo_test
        .servo()
        .extension_manager()
        .install_from_chrome_web_store("https://example.com/not-a-store-page", move |result| {
            let _ = sender.send(result);
        });
    // The callback is called on another thread, even for a bad id.
    assert!(matches!(
        receiver.recv_timeout(std::time::Duration::from_secs(5)),
        Ok(Err(ExtensionInstallError::InvalidId(_)))
    ));
}

/// Installs uBlock Origin Lite from the Chrome Web Store. Needs the network.
#[test]
#[ignore = "downloads from the Chrome Web Store"]
fn test_install_from_chrome_web_store() {
    let servo_test = ServoTest::new();
    let result = Arc::new(Mutex::new(None));
    let result_clone = result.clone();
    servo_test.servo().extension_manager().install_from_chrome_web_store(
        "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh",
        move |result| *result_clone.lock().unwrap() = Some(result),
    );
    let result_clone = result.clone();
    servo_test.spin(move || result_clone.lock().unwrap().is_none());
    let summary = result.lock().unwrap().take().unwrap().unwrap();
    println!("{summary:?}");
    assert_eq!(summary.name, "uBlock Origin Lite");
    assert!(summary.rule_count > 10_000);
}
