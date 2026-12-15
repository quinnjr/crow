/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last `WebView` or delegate handle closes the webview, so the
// tests clone them even where clippy thinks the clone is redundant.
#![allow(clippy::redundant_clone)]

//! Tests for the `network_cookies_block_third_party` preference.

mod common;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use satellite::net::test_util::{make_body, make_server, replace_host_table};
use satellite::{JSValue, PrefValue, Preferences, ServoUrl, WebView, WebViewBuilder};

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

/// A tracker frame embedded in a page from another site can neither send nor read the
/// tracker's cookies, while the tracker's own top-level page still can.
#[test]
fn test_cross_site_iframe_cookies_are_blocked() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            network_cookies_block_third_party: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let ip = "127.0.0.1".parse().unwrap();
    replace_host_table(HashMap::from([
        ("www.news.test".to_owned(), ip),
        ("www.tracker.test".to_owned(), ip),
    ]));

    // The tracker's page reports the cookies it can see to its parent, if it has one.
    let tracker_got_cookie = Arc::new(AtomicBool::new(false));
    let tracker_got_cookie_in_handler = tracker_got_cookie.clone();
    let tracker_handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            // The tracker's own top-level page also fetches /favicon.ico, first-party and
            // with the cookie, and under load that request can arrive after the iframe
            // check starts. Every other request counts.
            if request.uri().path() != "/favicon.ico" &&
                request.headers().contains_key(http::header::COOKIE)
            {
                tracker_got_cookie_in_handler.store(true, Ordering::SeqCst);
            }
            *response.body_mut() = make_body(
                b"<!DOCTYPE html><script>\
                  parent.postMessage(document.cookie || '<empty>', '*');\
                  </script>"
                    .to_vec(),
            );
        };
    let (tracker_server, tracker_url) = make_server(tracker_handler);
    let tracker_port = tracker_url.port().unwrap();
    let tracker_url = ServoUrl::parse(&format!("http://www.tracker.test:{tracker_port}/")).unwrap();

    let news_page = format!(
        "<!DOCTYPE html><script>\
         addEventListener('message', event => {{ window.iframeCookie = event.data; }});\
         </script>\
         <iframe src=\"http://www.tracker.test:{tracker_port}/\"></iframe>"
    );
    let news_handler =
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            *response.body_mut() = make_body(news_page.clone().into_bytes());
        };
    let (news_server, news_url) = make_server(news_handler);
    let news_url = ServoUrl::parse(&format!(
        "http://www.news.test:{}/",
        news_url.port().unwrap()
    ))
    .unwrap();

    // Visiting the tracker directly is first-party, so it can set its cookie.
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(tracker_url.into_url())
        .build();
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());
    let result = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.cookie = 'uid=123'; document.cookie",
    );
    assert_eq!(result, Ok(JSValue::String("uid=123".into())));

    // Embedded in the news site, the tracker gets no cookie with its request and sees
    // none from script.
    tracker_got_cookie.store(false, Ordering::SeqCst);
    delegate.reset();
    webview.load(news_url.into_url());
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());

    let mut iframe_cookie = JSValue::Null;
    for _ in 0..500 {
        iframe_cookie = evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.iframeCookie === undefined ? null : window.iframeCookie",
        )
        .unwrap();
        if iframe_cookie != JSValue::Null {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(iframe_cookie, JSValue::String("<empty>".into()));
    assert!(
        !tracker_got_cookie.load(Ordering::SeqCst),
        "the tracker iframe's request must not carry its cookie"
    );

    tracker_server.close();
    news_server.close();
}

/// Polls `expression` in `webview` until it stops being `null`, and returns its value.
fn wait_for_value(servo_test: &ServoTest, webview: WebView, expression: &'static str) -> JSValue {
    let mut value = JSValue::Null;
    for _ in 0..500 {
        value = evaluate_javascript(servo_test, webview.clone(), expression).unwrap();
        if value != JSValue::Null {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    value
}

/// Service workers are partitioned like cookies: a tracker frame embedded in a page from
/// another site can neither register a service worker nor find the one its own site
/// registered, so it can't use one to reach its first-party cookies.
#[test]
fn test_cross_site_iframe_cannot_use_service_workers() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            network_cookies_block_third_party: true,
            dom_serviceworker_enabled: true,
            // Storage keys, which service workers need, are only given out when
            // storage is enabled.
            dom_indexeddb_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    // The tracker is served from 127.0.0.1, a potentially trustworthy origin over plain
    // HTTP, as service workers need, and a different site from the news page.
    let ip = "127.0.0.1".parse().unwrap();
    replace_host_table(HashMap::from([("www.news.test".to_owned(), ip)]));

    // The tracker's page tries to register a service worker, then looks for a registration,
    // and reports both outcomes as `window.swResult` and to its parent, if it has one.
    let tracker_handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            if request.uri().path() == "/sw.js" {
                response.headers_mut().insert(
                    http::header::CONTENT_TYPE,
                    http::HeaderValue::from_static("text/javascript"),
                );
                *response.body_mut() = make_body(b"// An empty service worker.".to_vec());
                return;
            }
            *response.body_mut() = make_body(
                b"<!DOCTYPE html><script>\
                  (async () => {\
                    const registered = await navigator.serviceWorker.register('/sw.js')\
                      .then(() => 'registered', error => error.message);\
                    const found = await navigator.serviceWorker.getRegistration()\
                      .then(registration => registration === undefined ? 'none' : 'found',\
                            error => error.message);\
                    window.swResult = registered + ',' + found;\
                    if (parent !== window) { parent.postMessage(window.swResult, '*'); }\
                  })();\
                  </script>"
                    .to_vec(),
            );
        };
    let (tracker_server, tracker_url) = make_server(tracker_handler);
    let tracker_port = tracker_url.port().unwrap();
    let tracker_url = ServoUrl::parse(&format!("http://127.0.0.1:{tracker_port}/")).unwrap();

    let news_page = format!(
        "<!DOCTYPE html><script>\
         addEventListener('message', event => {{ window.iframeResult = event.data; }});\
         </script>\
         <iframe src=\"http://127.0.0.1:{tracker_port}/\"></iframe>"
    );
    let news_handler =
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            *response.body_mut() = make_body(news_page.clone().into_bytes());
        };
    let (news_server, news_url) = make_server(news_handler);
    let news_url = ServoUrl::parse(&format!(
        "http://www.news.test:{}/",
        news_url.port().unwrap()
    ))
    .unwrap();

    // First-party, the tracker can use service workers.
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(tracker_url.into_url())
        .build();
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());
    let first_party = wait_for_value(
        &servo_test,
        webview.clone(),
        "window.swResult === undefined ? null : window.swResult",
    );
    let JSValue::String(first_party) = first_party else {
        panic!("the first-party page reported no result: {first_party:?}");
    };
    assert_eq!(
        &*first_party, "registered,found",
        "a first-party page may register a service worker"
    );

    // Embedded in the news site, it can do neither.
    delegate.reset();
    webview.load(news_url.into_url());
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());
    let third_party = wait_for_value(
        &servo_test,
        webview.clone(),
        "window.iframeResult === undefined ? null : window.iframeResult",
    );
    assert_eq!(
        third_party,
        JSValue::String("Cannot register a ServiceWorker from a third-party context,none".into())
    );

    tracker_server.close();
    news_server.close();
}

/// Service worker partitioning is checked on every use, like cookies: once third-party
/// cookies are blocked, a frame that registered a service worker before can no longer
/// message or unregister it, and gets no more messages from it.
#[test]
fn test_service_worker_partitioning_applies_to_existing_registrations() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            network_cookies_block_third_party: false,
            dom_serviceworker_enabled: true,
            // Storage keys, which service workers need, are only given out when
            // storage is enabled.
            dom_indexeddb_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    // As in `test_cross_site_iframe_cannot_use_service_workers`, the tracker is served
    // from 127.0.0.1. The news page is on another site, news.localhost, which is also
    // potentially trustworthy: the tracker frame must be a secure context to use the
    // registration it gets.
    let ip = "127.0.0.1".parse().unwrap();
    replace_host_table(HashMap::from([("news.localhost".to_owned(), ip)]));

    // The tracker frame registers a service worker, keeps the registration and sends the
    // worker two messages. The worker answers "now" at once, and "later" once the server
    // says that third-party cookies are blocked, then tells the server it did. The frame
    // passes on what it gets. When its parent asks, the frame tries to message and
    // unregister the worker, and reports both outcomes.
    let blocked = Arc::new(AtomicBool::new(false));
    let answered_later = Arc::new(AtomicBool::new(false));
    let blocked_in_handler = blocked.clone();
    let answered_later_in_handler = answered_later.clone();
    let tracker_handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            if request.uri().path() == "/sw.js" {
                response.headers_mut().insert(
                    http::header::CONTENT_TYPE,
                    http::HeaderValue::from_static("text/javascript"),
                );
                *response.body_mut() = make_body(
                    b"self.onmessage = async event => {\
                        if (event.data === 'now') { event.source.postMessage('now'); return; }\
                        const ask = async () =>\
                          (await fetch('/blocked', { cache: 'no-store' })).text();\
                        while (await ask() !== 'yes') {\
                          await new Promise(resolve => setTimeout(resolve, 20));\
                        }\
                        event.source.postMessage('later');\
                        await fetch('/answered', { cache: 'no-store' });\
                      };"
                    .to_vec(),
                );
                return;
            }
            if request.uri().path() == "/blocked" {
                let blocked = blocked_in_handler.load(Ordering::SeqCst);
                let answer: &[u8] = if blocked { b"yes" } else { b"no" };
                *response.body_mut() = make_body(answer.to_vec());
                return;
            }
            if request.uri().path() == "/answered" {
                answered_later_in_handler.store(true, Ordering::SeqCst);
                return;
            }
            *response.body_mut() = make_body(
                b"<!DOCTYPE html><script>\
                  navigator.serviceWorker.onmessage = event =>\
                    parent.postMessage('from-worker:' + event.data, '*');\
                  navigator.serviceWorker.register('/sw.js').then(\
                    registration => {\
                      window.swRegistration = registration;\
                      const worker = registration.installing || registration.waiting ||\
                        registration.active;\
                      worker.postMessage('now');\
                      worker.postMessage('later');\
                    },\
                    error => parent.postMessage(error.message, '*'));\
                  addEventListener('message', async () => {\
                    const registration = window.swRegistration;\
                    const worker = registration.installing || registration.waiting ||\
                      registration.active;\
                    let messaged;\
                    try { worker.postMessage('hello'); messaged = 'messaged'; }\
                    catch (error) { messaged = error.message; }\
                    const unregistered = await registration.unregister()\
                      .then(() => 'unregistered', error => error.message);\
                    parent.postMessage(messaged + ',' + unregistered, '*');\
                  });\
                  </script>"
                    .to_vec(),
            );
        };
    let (tracker_server, tracker_url) = make_server(tracker_handler);
    let tracker_port = tracker_url.port().unwrap();

    let news_page = format!(
        "<!DOCTYPE html><script>\
         window.fromWorker = [];\
         addEventListener('message', event => {{\
           if (String(event.data).startsWith('from-worker:')) {{\
             window.fromWorker.push(event.data);\
           }} else {{\
             window.iframeResult = event.data;\
           }}\
         }});\
         </script>\
         <iframe src=\"http://127.0.0.1:{tracker_port}/\"></iframe>"
    );
    let news_handler =
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            *response.body_mut() = make_body(news_page.clone().into_bytes());
        };
    let (news_server, news_url) = make_server(news_handler);
    let news_url = ServoUrl::parse(&format!(
        "http://news.localhost:{}/",
        news_url.port().unwrap()
    ))
    .unwrap();

    // With third-party cookies allowed, the embedded tracker registers a service worker
    // and exchanges messages with it.
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(news_url.into_url())
        .build();
    let delegate_clone = delegate.clone();
    servo_test.spin(move || !delegate_clone.url_changed.get());
    let from_worker = wait_for_value(
        &servo_test,
        webview.clone(),
        "window.fromWorker.length ? window.fromWorker.join() : (window.iframeResult ?? null)",
    );
    assert_eq!(from_worker, JSValue::String("from-worker:now".into()));

    // Once they are blocked, the registration it kept is of no use to it.
    servo_test
        .servo()
        .set_preference("network_cookies_block_third_party", PrefValue::Bool(true));
    let result = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.iframeResult = undefined; frames[0].postMessage('check', '*');",
    );
    assert!(result.is_ok(), "could not ask the frame: {result:?}");
    let outcomes = wait_for_value(
        &servo_test,
        webview.clone(),
        "window.iframeResult === undefined ? null : window.iframeResult",
    );
    assert_eq!(
        outcomes,
        JSValue::String(
            "Cannot message a ServiceWorker from a third-party context,\
             Cannot unregister a ServiceWorker from a third-party context"
                .into()
        )
    );

    // The worker's late answer is not delivered to the frame.
    blocked.store(true, Ordering::SeqCst);
    servo_test.spin(move || !answered_later.load(Ordering::SeqCst));
    let deadline = std::time::Instant::now() + Duration::from_millis(500);
    while std::time::Instant::now() < deadline {
        let from_worker =
            evaluate_javascript(&servo_test, webview.clone(), "window.fromWorker.join()");
        assert_eq!(from_worker, Ok(JSValue::String("from-worker:now".into())));
        std::thread::sleep(Duration::from_millis(50));
    }

    tracker_server.close();
    news_server.close();
}
