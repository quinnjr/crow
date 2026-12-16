/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last `WebView` or delegate handle closes the webview, so the
// tests clone them even where clippy thinks the clone is redundant.
#![allow(clippy::redundant_clone)]

//! Unit tests exercising Servo API functionality with multiprocess mode enabled.
//!
//! Since all Servo tests must run serially on the same thread, it is important
//! that tests never panic. In order to ensure this, use `anyhow::ensure!` instead
//! of `assert!` for test assertions. `ensure!` will produce a `Result::Err` in
//! place of panicking.

mod common;

use std::rc::Rc;

use common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use http::HeaderValue;
use satellite::config::{opts, prefs};
use satellite::net::test_util::{make_body, make_ssl_server};
use satellite::{JSValue, WebViewBuilder, run_content_process};

fn test_multiprocess_preference_observer() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let opts = opts::Opts {
            multiprocess: true,
            ..opts::Opts::default()
        };
        builder.opts(opts)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .build();

    let result = evaluate_javascript(&servo_test, webview.clone(), "window.ServoTestUtils");
    assert_eq!(result, Ok(JSValue::Undefined));

    let mut prefs = prefs::get().clone();
    prefs.dom_servo_helpers_enabled = true;
    prefs::set(prefs);

    delegate.load_status_changed.set(false);
    webview.reload();
    servo_test.spin(move || !delegate.load_status_changed.get());

    let result = evaluate_javascript(&servo_test, webview.clone(), "window.ServoTestUtils");
    assert!(matches!(result, Ok(JSValue::Object(..))));
}

/// The page for an invalid certificate runs in a content process, and the network in the
/// main one. Its button still accepts the certificate.
fn test_multiprocess_certificate_can_be_accepted() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let opts = opts::Opts {
            multiprocess: true,
            ..opts::Opts::default()
        };
        builder.opts(opts)
    });
    let (server, url) = make_ssl_server(|_, response| {
        response
            .headers_mut()
            .insert("Content-Type", HeaderValue::from_static("text/html"));
        *response.body_mut() = make_body(b"<title>site</title>".to_vec());
    });
    let mut url = url.as_url().clone();
    url.set_scheme("https").unwrap();
    url.set_host(Some("localhost")).unwrap();

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url)
        .build();
    let waiting = webview.clone();
    servo_test.spin(move || waiting.page_title().as_deref() != Some("Certificate error"));

    let click = "document.getElementById('allow').click(); 0";
    let result = evaluate_javascript(&servo_test, webview.clone(), click);
    assert_eq!(result, Ok(JSValue::Number(0.0)));
    let waiting = webview.clone();
    servo_test.spin(move || waiting.page_title().as_deref() != Some("site"));
    server.close();
}

fn main() {
    let mut token = None;
    let mut take_next = false;
    for arg in std::env::args() {
        if take_next {
            token = Some(arg);
            break;
        }
        if arg == "--content-process" {
            take_next = true;
        }
    }

    if let Some(token) = token {
        return run_content_process(token);
    }

    // See nextest custom test harness requirements:
    // <https://nexte.st/docs/design/custom-test-harnesses/>
    let args = std::env::args().collect::<Vec<_>>();

    // If there are no ignored tests or if the test harness doesn't support ignored tests,
    // the output MUST be empty
    if args.contains(&String::from("--ignored")) {
        return;
    }

    // Expected output:
    // ```
    // my-test-1: test
    // my-test-2: test
    // ```
    let tests: [(&str, fn()); 2] = [
        (
            "test_multiprocess_preference_observer",
            test_multiprocess_preference_observer,
        ),
        (
            "test_multiprocess_certificate_can_be_accepted",
            test_multiprocess_certificate_can_be_accepted,
        ),
    ];
    if args.contains(&String::from("--list")) {
        for (name, _) in tests {
            println!("{name}: test");
        }
        return;
    }

    // Servo starts only once per process, so nextest runs each test in a process of its
    // own, and names it. Without a name, run each one in a process of its own.
    if let Some((_, test)) = tests
        .iter()
        .find(|(name, _)| args.iter().skip(1).any(|arg| arg == name))
    {
        return test();
    }
    let program = std::env::current_exe().expect("no path to the test program");
    for (name, _) in tests {
        let status = std::process::Command::new(&program)
            .arg(name)
            .status()
            .expect("could not run a test");
        assert!(status.success(), "{name} failed");
    }
}
