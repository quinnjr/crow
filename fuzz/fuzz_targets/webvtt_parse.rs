/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fuzzes the WebVTT parser, which parses the text tracks that `<track>`
//! elements fetch.
//!
//! The whole input is the file, so that seeds and dictionary entries keep their
//! meaning. It is parsed twice: at once, and fed to the incremental parser in
//! chunks, the way it arrives from the network. Both must produce the same
//! cues, because where the network splits a file must not change its meaning.

#![no_main]

use std::cell::RefCell;

use libfuzzer_sys::fuzz_target;
use satellite::webvtt::cue::settings::WebVttCue;
use satellite::webvtt::{IncrementalWebVTTParser, WebVttParserSink};

#[derive(Default)]
struct Sink {
    cues: RefCell<Vec<WebVttCue>>,
}

impl WebVttParserSink<()> for Sink {
    fn consume_cue(&self, _: &mut (), cue: WebVttCue) {
        self.cues.borrow_mut().push(cue);
    }
}

/// The cues a parser produced, as text: `WebVttCue` holds floats, and a NaN
/// would not be equal to itself.
fn cues(parser: &IncrementalWebVTTParser<(), Sink>) -> String {
    format!("{:?}", parser.sink.cues.borrow())
}

/// Splits `text` at char boundaries into chunks of 1 to 64 bytes. The sizes come
/// from a generator seeded with the text, so that a crash reproduces from the
/// input alone, and any change to the input moves the splits.
fn chunks(text: &str) -> Vec<&str> {
    // FNV-1a, then xorshift64.
    let mut state = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    }) | 1;
    let mut rest = text;
    let mut chunks = Vec::new();
    while !rest.is_empty() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let mut at = (1 + (state % 64) as usize).min(rest.len());
        while !rest.is_char_boundary(at) {
            at += 1;
        }
        let (chunk, tail) = rest.split_at(at);
        chunks.push(chunk);
        rest = tail;
    }
    chunks
}

fuzz_target!(|data: &[u8]| {
    // The engine decodes track files as UTF-8, replacing invalid sequences.
    let text = String::from_utf8_lossy(data);

    let mut whole = IncrementalWebVTTParser::new(Sink::default());
    let _ = whole.parse_sync(&mut (), &text);

    let mut incremental = IncrementalWebVTTParser::new(Sink::default());
    let chunks = chunks(&text);
    for chunk in &chunks {
        let _ = incremental.parse(&mut (), chunk);
    }
    let _ = incremental.end(&mut ());

    assert_eq!(
        cues(&whole),
        cues(&incremental),
        "parsing in the chunks {chunks:?} gave other cues than parsing at once",
    );
});
