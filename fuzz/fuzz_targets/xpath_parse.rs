/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fuzzes the XPath expression parser, which parses the strings that web
//! content passes to `document.evaluate()` and
//! `XPathEvaluator.createExpression()`.
//!
//! The whole input is the expression, so that seeds and dictionary entries
//! keep their meaning. It is parsed with and without a namespace resolver, in
//! an HTML and in an XML document, because each of those takes other paths.

#![no_main]

use libfuzzer_sys::fuzz_target;
use satellite::xpath::NamespaceResolver;

/// A namespace resolver that knows some prefixes and not others, so that the
/// fuzzer reaches both outcomes of prefix resolution.
#[derive(Clone, Debug)]
struct Resolver;

impl NamespaceResolver for Resolver {
    type Context = ();

    fn resolve_namespace_prefix(&self, _: &mut (), prefix: &str) -> Option<String> {
        match prefix {
            "html" | "h" => Some("http://www.w3.org/1999/xhtml".to_owned()),
            "svg" => Some("http://www.w3.org/2000/svg".to_owned()),
            _ if prefix.len() % 2 == 0 => Some(format!("urn:fuzz:{prefix}")),
            _ => None,
        }
    }
}

fuzz_target!(|data: &[u8]| {
    // Script passes UTF-16 that the bindings convert lossily, so invalid
    // input is converted the same way rather than thrown away.
    let expression = String::from_utf8_lossy(data);
    for is_in_html_document in [false, true] {
        let _ = satellite::xpath::parse::<Resolver>(&mut (), &expression, None, is_in_html_document);
        let _ = satellite::xpath::parse(&mut (), &expression, Some(Resolver), is_in_html_document);
    }
});
