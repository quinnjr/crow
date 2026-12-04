/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `urlFilter` patterns, matched without regular expressions.
//!
//! <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest#url_filter_syntax>
//!
//! - `||` at the start anchors to the start of the host or of one of its
//!   labels.
//! - `|` at the start or end anchors to the start or end of the URL.
//! - `*` matches any run of characters.
//! - `^` matches one separator character, or the end of the URL.
//!
//! A filter also yields its *tokens*: runs of ASCII letters and digits that
//! must appear whole in any URL it matches. [`crate::dnr::Ruleset`] files
//! each rule under one token, so a request only tries the rules filed under
//! the tokens of its URL.

use url::{Position, Url};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Part {
    Literal(Box<[u8]>),
    Wildcard,
    Separator,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StartAnchor {
    None,
    /// `|`: the start of the URL.
    Url,
    /// `||`: the start of the host or of one of its labels.
    Domain,
}

/// A compiled `urlFilter`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UrlFilter {
    parts: Box<[Part]>,
    start: StartAnchor,
    end_anchored: bool,
    case_sensitive: bool,
}

/// A URL prepared once per request for every filter that looks at it.
#[derive(Debug)]
pub struct PreparedUrl<'a> {
    original: &'a str,
    lower: String,
    host_start: usize,
    host_end: usize,
    /// Byte ranges of the tokens of `lower`, without duplicates.
    tokens: Vec<(usize, usize)>,
}

impl<'a> PreparedUrl<'a> {
    pub fn new(url: &'a Url) -> PreparedUrl<'a> {
        let original = url.as_str();
        let lower = original.to_ascii_lowercase();
        let host_start = url[..Position::BeforeHost].len();
        let host_end = url[..Position::AfterHost].len();
        let mut tokens: Vec<(usize, usize)> = Vec::new();
        for_each_token(lower.as_bytes(), |start, end| {
            let token = &lower.as_bytes()[start..end];
            if !tokens
                .iter()
                .any(|&(s, e)| &lower.as_bytes()[s..e] == token)
            {
                tokens.push((start, end));
            }
        });
        PreparedUrl {
            original,
            lower,
            host_start,
            host_end,
            tokens,
        }
    }

    /// The URL's tokens, lower case.
    pub fn tokens(&self) -> impl Iterator<Item = &str> {
        self.tokens
            .iter()
            .map(|&(start, end)| &self.lower[start..end])
    }
}

/// Calls `found(start, end)` for each maximal run of ASCII letters and
/// digits in `text`.
fn for_each_token(text: &[u8], mut found: impl FnMut(usize, usize)) {
    let mut start = None;
    for (index, byte) in text.iter().enumerate() {
        match (byte.is_ascii_alphanumeric(), start) {
            (true, None) => start = Some(index),
            (false, Some(begin)) => {
                found(begin, index);
                start = None;
            },
            _ => {},
        }
    }
    if let Some(begin) = start {
        found(begin, text.len());
    }
}

/// Whether `byte` is a separator for `^`: anything but a letter, a digit,
/// or one of `_ - . %`.
fn is_separator(byte: u8) -> bool {
    !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'%'))
}

/// The first index at or after `from` where `needle` occurs in `haystack`.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let (&first, rest) = needle.split_first()?;
    let mut index = from;
    while index + needle.len() <= haystack.len() {
        let offset = haystack[index..haystack.len() - rest.len()]
            .iter()
            .position(|&byte| byte == first)?;
        index += offset;
        if &haystack[index + 1..index + needle.len()] == rest {
            return Some(index);
        }
        index += 1;
    }
    None
}

impl UrlFilter {
    /// Compiles a `urlFilter`.
    pub fn parse(filter: &str, case_sensitive: bool) -> Result<UrlFilter, String> {
        if filter.is_empty() {
            return Err("urlFilter must not be empty".into());
        }
        if !filter.is_ascii() {
            return Err("urlFilter must be ASCII".into());
        }
        let (start, rest) = if let Some(rest) = filter.strip_prefix("||") {
            (StartAnchor::Domain, rest)
        } else if let Some(rest) = filter.strip_prefix('|') {
            (StartAnchor::Url, rest)
        } else {
            (StartAnchor::None, filter)
        };
        let (rest, end_anchored) = match rest.strip_suffix('|') {
            Some(rest) => (rest, true),
            None => (rest, false),
        };
        if rest.contains('|') {
            return Err("| may appear only at the start or end of urlFilter".into());
        }

        let mut parts = Vec::new();
        let mut literal = Vec::new();
        for &byte in rest.as_bytes() {
            let special = match byte {
                b'*' => Part::Wildcard,
                b'^' => Part::Separator,
                _ => {
                    literal.push(if case_sensitive {
                        byte
                    } else {
                        byte.to_ascii_lowercase()
                    });
                    continue;
                },
            };
            if !literal.is_empty() {
                parts.push(Part::Literal(std::mem::take(&mut literal).into()));
            }
            // `**` is the same as `*`.
            if !(special == Part::Wildcard && parts.last() == Some(&Part::Wildcard)) {
                parts.push(special);
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Literal(literal.into()));
        }
        Ok(UrlFilter {
            parts: parts.into(),
            start,
            end_anchored,
            case_sensitive,
        })
    }

    /// The tokens a matching URL must contain whole, lower case.
    pub fn tokens(&self) -> Vec<String> {
        let mut tokens = Vec::new();
        for (index, part) in self.parts.iter().enumerate() {
            let Part::Literal(literal) = part else {
                continue;
            };
            let before_is_boundary = if index == 0 {
                self.start != StartAnchor::None
            } else {
                self.parts[index - 1] == Part::Separator
            };
            let after_is_boundary = match self.parts.get(index + 1) {
                None => self.end_anchored,
                Some(next) => *next == Part::Separator,
            };
            for_each_token(literal, |start, end| {
                let touches_start = start == 0 && !before_is_boundary;
                let touches_end = end == literal.len() && !after_is_boundary;
                if !touches_start && !touches_end {
                    let token = String::from_utf8_lossy(&literal[start..end]);
                    tokens.push(token.to_ascii_lowercase());
                }
            });
        }
        tokens
    }

    /// Whether the filter matches `url`.
    pub fn matches(&self, url: &PreparedUrl) -> bool {
        let text = if self.case_sensitive {
            url.original.as_bytes()
        } else {
            url.lower.as_bytes()
        };
        match self.start {
            StartAnchor::Url => self.match_from(0, text, 0),
            StartAnchor::Domain => {
                if url.host_start >= url.host_end {
                    return false;
                }
                let host = &text[url.host_start..url.host_end];
                std::iter::once(url.host_start)
                    .chain(
                        host.iter()
                            .enumerate()
                            .filter(|&(_, &byte)| byte == b'.')
                            .map(|(index, _)| url.host_start + index + 1),
                    )
                    .any(|start| self.match_from(0, text, start))
            },
            StartAnchor::None => match self.parts.first() {
                // Jump straight to each place the first literal occurs.
                Some(Part::Literal(literal)) => {
                    let mut from = 0;
                    while let Some(found) = find(text, literal, from) {
                        if self.match_from(0, text, found) {
                            return true;
                        }
                        from = found + 1;
                    }
                    false
                },
                _ => (0..=text.len()).any(|start| self.match_from(0, text, start)),
            },
        }
    }

    /// Whether `parts[part..]` matches `text` from `position`.
    fn match_from(&self, part: usize, text: &[u8], position: usize) -> bool {
        let Some(current) = self.parts.get(part) else {
            return !self.end_anchored || position == text.len();
        };
        match current {
            Part::Literal(literal) => {
                text[position..].starts_with(literal) &&
                    self.match_from(part + 1, text, position + literal.len())
            },
            Part::Separator => {
                if position == text.len() {
                    // `^` matches the end of the URL.
                    self.match_from(part + 1, text, position)
                } else {
                    is_separator(text[position]) && self.match_from(part + 1, text, position + 1)
                }
            },
            Part::Wildcard => match self.parts.get(part + 1) {
                None => true,
                Some(Part::Literal(literal)) => {
                    let mut from = position;
                    while let Some(found) = find(text, literal, from) {
                        if self.match_from(part + 1, text, found) {
                            return true;
                        }
                        from = found + 1;
                    }
                    false
                },
                Some(_) => {
                    (position..=text.len()).any(|next| self.match_from(part + 1, text, next))
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(filter: &str, url: &str) -> bool {
        let url = Url::parse(url).unwrap();
        UrlFilter::parse(filter, false)
            .unwrap()
            .matches(&PreparedUrl::new(&url))
    }

    #[test]
    fn domain_anchor_and_separator() {
        assert!(matches("||ads.example^", "https://ads.example/banner.js"));
        assert!(matches("||ads.example^", "https://cdn.ads.example:8080/x"));
        assert!(matches("||ads.example^", "http://ads.example"));
        assert!(matches("||ads.example^", "https://user@ads.example/"));
        assert!(!matches("||ads.example^", "https://badads.example/"));
        assert!(!matches("||ads.example^", "https://ads.example.com/"));
        assert!(!matches(
            "||ads.example^",
            "https://site.example/?u=https://ads.example/"
        ));
    }

    #[test]
    fn plain_anchors_and_wildcards() {
        assert!(matches(
            "|https://*/track.gif|",
            "https://a.example/track.gif"
        ));
        assert!(!matches(
            "|https://*/track.gif|",
            "https://a.example/track.gif?x"
        ));
        assert!(matches("/pixel.", "https://a.example/img/PIXEL.png"));
        assert!(matches(
            "ad*banner*.gif",
            "https://a.example/ad/x/banner/1.gif"
        ));
        assert!(!matches(
            "ad*banner*.gif",
            "https://a.example/ad/x/banner/1.png"
        ));
        assert!(matches("*", "https://a.example/"));
        assert!(matches("^ad^", "https://a.example/ad/x"));
        assert!(matches("/ad^", "https://a.example/ad"));
        assert!(!matches("/ad^", "https://a.example/ad.js"));
    }

    #[test]
    fn case_sensitivity() {
        let url = Url::parse("https://a.example/img/PIXEL.png").unwrap();
        let prepared = PreparedUrl::new(&url);
        assert!(!UrlFilter::parse("pixel", true).unwrap().matches(&prepared));
        assert!(UrlFilter::parse("PIXEL", true).unwrap().matches(&prepared));
    }

    #[test]
    fn tokens_are_only_whole_runs() {
        let tokens = |filter: &str| UrlFilter::parse(filter, false).unwrap().tokens();
        assert_eq!(tokens("||ads.example^"), ["ads", "example"]);
        // The first and last runs could be part of longer runs in the URL.
        assert_eq!(tokens("banner/ad/x"), ["ad"]);
        assert_eq!(
            tokens("|https://cdn.example/t.js|"),
            ["https", "cdn", "example", "t", "js"]
        );
        assert_eq!(tokens("*track*"), Vec::<String>::new());
        assert_eq!(tokens("^Pixel^"), ["pixel"]);
    }

    #[test]
    fn rejects_bad_filters() {
        assert!(UrlFilter::parse("", false).is_err());
        assert!(UrlFilter::parse("a|b", false).is_err());
        assert!(UrlFilter::parse("é", false).is_err());
    }

    #[test]
    fn url_tokens() {
        let url = Url::parse("https://cdn.example/a/cdn.js?x=1").unwrap();
        let prepared = PreparedUrl::new(&url);
        let tokens: Vec<_> = prepared.tokens().collect();
        assert_eq!(tokens, ["https", "cdn", "example", "a", "js", "x", "1"]);
    }
}
