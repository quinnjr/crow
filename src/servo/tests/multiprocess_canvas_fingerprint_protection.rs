/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Canvas fingerprinting protection with multiprocess mode enabled: changing
//! the mode at runtime must reach pages running in content processes.
//!
//! Like `multiprocess.rs`, this runs as a custom test harness, because the
//! same binary also has to run as the content process.

mod common;

use std::rc::Rc;

use common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use crow::{JSValue, PrefValue, WebViewBuilder, run_content_process};
use servo_config::opts;
use url::Url;

const IMAGE_HASH: &str = r##"
(() => {
  const canvas = document.createElement("canvas");
  canvas.width = 64;
  canvas.height = 32;
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "#f60";
  ctx.fillRect(2, 2, 40, 20);
  ctx.fillStyle = "rgba(0, 102, 153, 0.7)";
  ctx.fillText("Crow fp", 4, 20);
  let h = 2166136261;
  for (const b of ctx.getImageData(0, 0, 64, 32).data) {
    h ^= b;
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h;
})()
"##;

fn test_multiprocess_canvas_fingerprint_protection_mode_change() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse("data:text/html,<!DOCTYPE html>").unwrap())
        .delegate(delegate.clone())
        .build();
    let image_hash = || evaluate_javascript(&servo_test, webview.clone(), IMAGE_HASH);

    let clean = image_hash();
    assert!(matches!(clean, Ok(JSValue::Number(_))), "{clean:?}");

    // No reload: the page already running in the content process must see the
    // new mode.
    servo_test.servo().set_preference(
        "privacy_canvas_fingerprint_protection",
        PrefValue::Str("noise".into()),
    );
    let noised = image_hash();
    assert_ne!(noised, clean);
    assert_eq!(image_hash(), noised);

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
