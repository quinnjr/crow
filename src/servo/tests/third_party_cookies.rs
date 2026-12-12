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
use satellite::{JSValue, Preferences, ServoUrl, WebViewBuilder};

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
