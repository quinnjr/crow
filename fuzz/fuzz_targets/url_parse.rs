/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fuzzes URL parsing through `ServoUrl`, which every navigation, fetch and
//! `href` goes through.
//!
//! The whole input is the URL, so that seeds and dictionary entries keep their
//! meaning. It is parsed alone and against bases of several kinds. The URL
//! Standard requires serializing to be idempotent: a parsed URL, serialized and
//! parsed again, must serialize to the same string.

#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use satellite::url::ServoUrl;

static BASES: LazyLock<Vec<ServoUrl>> = LazyLock::new(|| {
    [
        "https://user:pass@example.com:8080/a/b/c?q=1#frag",
        "http://[::1]/",
        "file:///C:/dir/file.txt",
        "data:text/plain,base",
        "blob:https://example.com/0f2f5d8e-6c3e-4c8b-9a3a-2f6b1c9e0d11",
        "about:blank",
        "web+custom:/opaque/path",
    ]
    .iter()
    .map(|base| ServoUrl::parse(base).expect("the fuzz target's base URLs parse"))
    .collect()
});

fn check_idempotent(url: &ServoUrl) {
    let serialized = url.as_str();
    let reparsed = ServoUrl::parse(serialized).unwrap_or_else(|error| {
        panic!("{serialized:?} was serialized, but fails to parse: {error}")
    });
    assert_eq!(
        serialized,
        reparsed.as_str(),
        "serializing is not idempotent"
    );
}

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Ok(url) = ServoUrl::parse(input) {
        check_idempotent(&url);
        // These derive from the parsed URL, and must not panic for any of them.
        let _ = url.origin();
        let _ = url.is_secure_scheme();
        let _ = url.is_potentially_trustworthy();
    }
    for base in BASES.iter() {
        if let Ok(url) = ServoUrl::parse_with_base(Some(base), input) {
            check_idempotent(&url);
            let _ = url.join(input);
        }
    }
});
