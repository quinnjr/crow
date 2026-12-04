/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Match patterns, as `host_permissions` and `webRequest` filters use them.
//!
//! <https://developer.chrome.com/docs/extensions/develop/concepts/match-patterns>

use std::fmt;

use url::Url;

/// A parsed match pattern such as `*://*.example.com/*` or `<all_urls>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatchPattern {
    scheme: SchemePattern,
    host: HostPattern,
    path: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum SchemePattern {
    /// `<all_urls>`: every scheme an extension may see.
    AllUrls,
    /// `*`: `http` or `https` (and `ws` or `wss`).
    Web,
    Exact(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum HostPattern {
    Any,
    /// `*.example.com`: the domain and its subdomains.
    Subdomains(String),
    Exact(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidMatchPattern(pub String);

impl fmt::Display for InvalidMatchPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid match pattern {:?}", self.0)
    }
}

impl std::error::Error for InvalidMatchPattern {}

const ALL_URLS_SCHEMES: &[&str] = &["http", "https", "ws", "wss", "ftp", "file", "data"];

impl MatchPattern {
    /// Parses a match pattern.
    pub fn parse(pattern: &str) -> Result<MatchPattern, InvalidMatchPattern> {
        let invalid = || InvalidMatchPattern(pattern.to_owned());
        if pattern == "<all_urls>" {
            return Ok(MatchPattern {
                scheme: SchemePattern::AllUrls,
                host: HostPattern::Any,
                path: "/*".to_owned(),
            });
        }
        let (scheme, rest) = pattern.split_once("://").ok_or_else(invalid)?;
        let scheme = match scheme {
            "*" => SchemePattern::Web,
            "http" | "https" | "ws" | "wss" | "ftp" | "file" | "data" => {
                SchemePattern::Exact(scheme.to_owned())
            },
            _ => return Err(invalid()),
        };
        let (host, path) = match rest.find('/') {
            Some(slash) => rest.split_at(slash),
            None => return Err(invalid()),
        };
        // A port, as in `https://localhost:8080/*`, is allowed but not
        // matched on, as in Chrome.
        let host = match host.rsplit_once(':') {
            Some((name, port))
                if !host.ends_with(']') &&
                    (port == "*" ||
                        (!port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))) =>
            {
                name
            },
            _ => host,
        };
        let host = match host {
            "*" => HostPattern::Any,
            "" if scheme == SchemePattern::Exact("file".to_owned()) => HostPattern::Any,
            // `*.` must be followed by a domain: `*.` and `*..com` are refused,
            // as in Chrome.
            _ if host.starts_with("*.") => {
                let domain = &host[2..];
                if domain.is_empty() || domain.starts_with('.') || domain.contains('*') {
                    return Err(invalid());
                }
                HostPattern::Subdomains(domain.to_ascii_lowercase())
            },
            _ if host.contains('*') || host.is_empty() => return Err(invalid()),
            _ => HostPattern::Exact(host.to_ascii_lowercase()),
        };
        Ok(MatchPattern {
            scheme,
            host,
            path: path.to_owned(),
        })
    }

    /// Whether `url` matches this pattern.
    pub fn matches(&self, url: &Url) -> bool {
        if !self.matches_scheme_and_host(url) {
            return false;
        }
        let mut path = url.path().to_owned();
        if let Some(query) = url.query() {
            path.push('?');
            path.push_str(query);
        }
        glob_matches(&self.path, &path)
    }

    /// Whether `url`'s scheme and host match, whatever its path. Host
    /// permissions are checked this way: Chrome ignores their paths.
    pub fn matches_scheme_and_host(&self, url: &Url) -> bool {
        let scheme_matches = match &self.scheme {
            SchemePattern::AllUrls => ALL_URLS_SCHEMES.contains(&url.scheme()),
            SchemePattern::Web => matches!(url.scheme(), "http" | "https" | "ws" | "wss"),
            SchemePattern::Exact(scheme) => url.scheme() == scheme,
        };
        if !scheme_matches {
            return false;
        }
        let host = url.host_str().unwrap_or("");
        match &self.host {
            HostPattern::Any => true,
            HostPattern::Subdomains(domain) => crate::request::host_is_within(host, domain),
            HostPattern::Exact(exact) => host.eq_ignore_ascii_case(exact),
        }
    }
}

/// Matches `text` against `glob`, where `*` matches any run of characters.
fn glob_matches(glob: &str, text: &str) -> bool {
    let mut parts = glob.split('*');
    let Some(first) = parts.next() else {
        return text.is_empty();
    };
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        // No `*` at all: the whole text must have matched.
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(index) => rest = &rest[index + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn all_urls_matches_web_schemes() {
        let pattern = MatchPattern::parse("<all_urls>").unwrap();
        assert!(pattern.matches(&url("https://example.com/a")));
        assert!(pattern.matches(&url("ws://example.com/")));
        assert!(!pattern.matches(&url("chrome://settings/")));
    }

    #[test]
    fn wildcard_scheme_and_subdomains() {
        let pattern = MatchPattern::parse("*://*.example.com/*").unwrap();
        assert!(pattern.matches(&url("http://example.com/")));
        assert!(pattern.matches(&url("https://cdn.example.com/x.js?y=1")));
        assert!(!pattern.matches(&url("https://example.org/")));
        assert!(!pattern.matches(&url("ftp://example.com/")));
    }

    #[test]
    fn path_glob() {
        let pattern = MatchPattern::parse("https://example.com/ads/*.js").unwrap();
        assert!(pattern.matches(&url("https://example.com/ads/a/b.js")));
        assert!(!pattern.matches(&url("https://example.com/ads/a.css")));
        assert!(!pattern.matches(&url("https://example.com/other/a.js")));
    }

    #[test]
    fn ports_are_ignored_and_host_checks_ignore_paths() {
        let pattern = MatchPattern::parse("https://localhost:8080/app/*").unwrap();
        assert!(pattern.matches(&url("https://localhost:8080/app/x")));
        assert!(pattern.matches(&url("https://localhost/app/x")));
        assert!(!pattern.matches(&url("https://localhost/other")));
        assert!(pattern.matches_scheme_and_host(&url("https://localhost/other")));
    }

    #[test]
    fn rejects_malformed_patterns() {
        for bad in [
            "example.com",
            "gopher://x/",
            "https://exa*mple.com/",
            "https://*./",
            "https://*..com/",
            "https://x",
        ] {
            assert!(MatchPattern::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn glob_without_wildcard_is_exact() {
        assert!(glob_matches("/a", "/a"));
        assert!(!glob_matches("/a", "/ab"));
        assert!(glob_matches("*", ""));
    }
}
