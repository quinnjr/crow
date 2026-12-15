/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last `WebView` or delegate handle closes the webview, so a clone
// clippy calls redundant can keep the test's webview alive.
#![allow(clippy::redundant_clone)]

//! Canvas fingerprinting protection with multiprocess mode enabled: changing
//! the mode at runtime must reach pages running in content processes, and shared
//! workers, which run in a process of their own.
//!
//! Like `multiprocess.rs`, this runs as a custom test harness, because the
//! same binary also has to run as the content process.

mod common;

use std::collections::HashMap;
use std::rc::Rc;

use common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use satellite::config::opts;
use satellite::net::test_util::{make_body, make_server, replace_host_table};
use satellite::{JSValue, LoadStatus, PrefValue, Preferences, WebViewBuilder, run_content_process};
use url::Url;

const IMAGE_HASH: &str = r##"
(() => {
  const canvas = new OffscreenCanvas(64, 32);
  const ctx = canvas.getContext("2d");
  // Hundreds of distinct colours, so that some get noise whatever the key.
  for (let i = 0; i < 512; i++) {
    ctx.fillStyle = `rgb(${i % 256}, ${(i * 7) % 256}, ${(i * 13) % 256})`;
    ctx.fillRect(i % 64, i >> 6, 1, 1);
  }
  ctx.fillStyle = "#f60";
  ctx.fillRect(2, 12, 40, 10);
  ctx.fillStyle = "rgba(0, 102, 153, 0.7)";
  ctx.fillText("Satellite fp", 4, 20);
  let h = 2166136261;
  for (const b of ctx.getImageData(0, 0, 64, 32).data) {
    h ^= b;
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h;
})()
"##;

const PAGE: &str = r#"<!DOCTYPE html><title>fp</title>
<script>
  window.frameHash = null;
  addEventListener("message", event => { window.frameHash = event.data; });
  const frame = document.createElement("iframe");
  frame.referrerPolicy = "no-referrer";
  frame.src = `http://b.localhost:${location.port}/frame`;
  document.documentElement.appendChild(frame);
  window.workerHash = null;
  const worker = new SharedWorker("/worker.js");
  worker.port.onmessage = event => { window.workerHash = event.data; };
</script>"#;

fn test_multiprocess_canvas_fingerprint_protection_mode_change() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let opts = opts::Opts {
            multiprocess: true,
            ..Default::default()
        };
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            dom_offscreen_canvas_enabled: true,
            ..Default::default()
        };
        builder.opts(opts).preferences(preferences)
    });

    // An HTTP page, so the top-level site is known and noise mode adds noise:
    // a `data:` page has an opaque origin, which blocks instead. It embeds a
    // frame from another site, with a `no-referrer` policy, which hides the
    // page's origin from the frame's ancestor origins: the frame must still
    // use the page's key.
    replace_host_table(HashMap::from([
        ("a.localhost".to_owned(), "127.0.0.1".parse().unwrap()),
        ("b.localhost".to_owned(), "127.0.0.1".parse().unwrap()),
    ]));
    let frame = format!(
        "<!DOCTYPE html><script>addEventListener('message', () => \
         parent.postMessage({IMAGE_HASH}, '*'));</script>"
    );
    let worker = format!(
        "addEventListener('connect', event => {{ const port = event.ports[0]; \
         port.onmessage = () => port.postMessage({IMAGE_HASH}); }});"
    );
    let handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let body = if request.uri().path() == "/frame" {
                frame.clone().into_bytes()
            } else if request.uri().path() == "/worker.js" {
                response.headers_mut().insert(
                    http::header::CONTENT_TYPE,
                    http::HeaderValue::from_static("text/javascript"),
                );
                worker.clone().into_bytes()
            } else {
                PAGE.as_bytes().to_vec()
            };
            *response.body_mut() = make_body(body);
        };
    let (_server, url) = make_server(handler);
    let port = url.port().unwrap();

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse(&format!("http://a.localhost:{port}/")).unwrap())
        .delegate(delegate.clone())
        .build();
    servo_test.spin(|| webview.load_status() != LoadStatus::Complete);
    let image_hash = || evaluate_javascript(&servo_test, webview.clone(), IMAGE_HASH);
    // The same drawing's hash, read in the cross-site frame.
    let frame_image_hash = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.frameHash = null; frames[0].postMessage('hash', '*');",
        )
        .unwrap();
        for _ in 0..10_000 {
            let hash = evaluate_javascript(&servo_test, webview.clone(), "window.frameHash");
            if matches!(hash, Ok(JSValue::Number(_))) {
                return hash;
            }
            servo_test.servo().spin_event_loop();
        }
        panic!("The frame did not answer");
    };

    // The same drawing's hash, read in the page's shared worker. Its process gets the
    // new mode on another channel than the page does, so it may take a moment.
    let worker_image_hash = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.workerHash = null; worker.port.postMessage('hash');",
        )
        .unwrap();
        for _ in 0..10_000 {
            let hash = evaluate_javascript(&servo_test, webview.clone(), "window.workerHash");
            if matches!(hash, Ok(JSValue::Number(_))) {
                return hash;
            }
            servo_test.servo().spin_event_loop();
        }
        panic!("The shared worker did not answer");
    };
    let assert_worker_image_hash_becomes = |expected: &_| {
        let mut hash = worker_image_hash();
        for _ in 0..100 {
            if hash == *expected {
                return;
            }
            hash = worker_image_hash();
        }
        assert_eq!(hash, *expected);
    };

    let clean = image_hash();
    assert!(matches!(clean, Ok(JSValue::Number(_))), "{clean:?}");
    assert_eq!(frame_image_hash(), clean);
    assert_worker_image_hash_becomes(&clean);

    // No reload: the page already running in the content process must see the
    // new mode.
    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str("noise".into()),
    );
    let noised = image_hash();
    assert_ne!(noised, clean);
    assert_eq!(image_hash(), noised);
    // Keyed by the page's site, as the page itself is, not blocked as for an
    // unknown site.
    assert_eq!(frame_image_hash(), noised);
    assert_worker_image_hash_becomes(&noised);

    // Noise, not block: blocked pixels hash differently.
    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str("block".into()),
    );
    let blocked = image_hash();
    assert_ne!(blocked, noised);
    assert_ne!(blocked, clean);
    assert_worker_image_hash_becomes(&blocked);

    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str("off".into()),
    );
    assert_eq!(image_hash(), clean);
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
    if args.contains(&String::from("--ignored")) {
        return;
    }
    if args.contains(&String::from("--list")) {
        println!("test_multiprocess_canvas_fingerprint_protection_mode_change: test");
        return;
    }

    test_multiprocess_canvas_fingerprint_protection_mode_change();
}
