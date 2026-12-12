/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Tests for `<script>` elements with a TypeScript type, which the Spacey engine runs with
//! their types erased. They are a separate test binary because they turn on the
//! process-wide `js_spacey_enabled` preference.
//!
//! Scripts run by Spacey can not reach the DOM, so each script reports back by throwing: the
//! error is reported to the window, where a listener added through the (SpiderMonkey)
//! JavaScript evaluator records its message.
mod common;

use std::rc::Rc;
use std::time::{Duration, Instant};

use http::{HeaderValue, header};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use satellite::net::test_util::{make_body, make_server};
use satellite::{JSValue, Preferences, WebView, WebViewBuilder};

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

fn spacey_servo_test() -> ServoTest {
    ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            js_spacey_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    })
}

fn new_webview(servo_test: &ServoTest) -> WebView {
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate)
        .build();
    let result = evaluate_javascript(
        servo_test,
        webview.clone(),
        "window.errors = []; addEventListener('error', e => errors.push(e.message)); true",
    );
    assert_eq!(result, Ok(JSValue::Boolean(true)));
    webview
}

/// Inserts an inline `<script>` with the attribute `name` set to `value` and the text
/// `source`, and returns the messages of the errors reported while it ran, joined by `|`.
fn run_inline_script(
    servo_test: &ServoTest,
    webview: &WebView,
    name: &str,
    value: &str,
    source: &str,
) -> String {
    // A function keeps `s` out of the global scope, which every call shares. The arguments are
    // quoted with `{:?}`, which gives a valid JavaScript string literal for ASCII text only.
    let script = format!(
        "(() => {{ \
             errors.length = 0; \
             const s = document.createElement('script'); \
             s.setAttribute({name:?}, {value:?}); \
             s.text = {source:?}; \
             document.body.appendChild(s); \
             return errors.join('|'); \
         }})()"
    );
    evaluate_to_string(servo_test, webview, &script)
}

fn evaluate_to_string(servo_test: &ServoTest, webview: &WebView, script: &str) -> String {
    match evaluate_javascript(servo_test, webview.clone(), script) {
        Ok(JSValue::String(string)) => string,
        other => panic!("Unexpected evaluation result: {other:?}"),
    }
}

#[test]
fn test_typescript_script_types_are_erased_and_run() {
    let servo_test = spacey_servo_test();
    let webview = new_webview(&servo_test);
    let source = "type Answer = number; \
                  interface Box { value: Answer } \
                  function unbox<T extends Box>(box: T): Answer { return box.value; } \
                  throw new Error('ts-marker ' + unbox({ value: 42 } as Box));";

    for ty in [
        "script/typescript",
        "text/typescript",
        "application/typescript",
        "text/x-typescript",
        "application/x-typescript",
    ] {
        let errors = run_inline_script(&servo_test, &webview, "type", ty, source);
        assert!(errors.contains("ts-marker 42"), "type {ty}: {errors}");
    }
}

#[test]
fn test_typescript_language_attribute_runs_as_typescript() {
    let servo_test = spacey_servo_test();
    let webview = new_webview(&servo_test);
    let errors = run_inline_script(
        &servo_test,
        &webview,
        "language",
        "typescript",
        "const n: number = 7; throw new Error('ts-marker ' + n);",
    );
    assert!(errors.contains("ts-marker 7"), "{errors}");
}

#[test]
fn test_javascript_script_with_type_syntax_is_a_syntax_error() {
    let servo_test = spacey_servo_test();
    let webview = new_webview(&servo_test);
    let errors = run_inline_script(
        &servo_test,
        &webview,
        "type",
        "text/javascript",
        "const n: number = 7; throw new Error('ts-marker');",
    );
    assert!(errors.contains("SyntaxError"), "{errors}");
    assert!(!errors.contains("ts-marker"), "{errors}");
}

#[test]
fn test_external_typescript_script_types_are_erased_and_run() {
    let servo_test = spacey_servo_test();
    let webview = new_webview(&servo_test);

    // Served with a JavaScript type: Fetch still blocks TypeScript-looking MIME types such as
    // `video/mp2t`, a known limitation (see `SCRIPT_TS_MIMES`).
    static SOURCE: &[u8] = b"const n: number = 5; throw new Error('external-ts-marker ' + n);";
    let handler =
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/javascript"),
            );
            // The script is cross-origin: without CORS its error would be muted.
            response.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
            *response.body_mut() = make_body(SOURCE.to_vec());
        };
    let (server, url) = make_server(handler);

    let script = format!(
        "(() => {{ \
             errors.length = 0; \
             const s = document.createElement('script'); \
             s.type = 'text/typescript'; \
             s.crossOrigin = 'anonymous'; \
             s.src = {:?}; \
             s.onload = s.onerror = () => {{ window.scriptDone = true; }}; \
             document.body.appendChild(s); \
             return 'appended'; \
         }})()",
        url.url().as_str()
    );
    assert_eq!(
        evaluate_to_string(&servo_test, &webview, &script),
        "appended"
    );

    // The script is fetched and run asynchronously; every evaluation spins the event loop.
    let check = "window.scriptDone ? 'done ' + errors.join('|') : ''";
    let deadline = Instant::now() + Duration::from_secs(10);
    let errors = loop {
        let errors = evaluate_to_string(&servo_test, &webview, check);
        if !errors.is_empty() {
            break errors;
        }
        assert!(
            Instant::now() < deadline,
            "the external TypeScript script never loaded or failed to load"
        );
    };
    server.close();
    assert!(errors.contains("external-ts-marker 5"), "{errors}");
}
