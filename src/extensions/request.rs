/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The request as extensions see it.

use serde::Deserialize;
use url::Url;

/// A request's type, as `declarativeNetRequest.ResourceType` and
/// `webRequest.ResourceType` name it.
///
/// <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest#type-ResourceType>
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ResourceType {
    MainFrame,
    SubFrame,
    Stylesheet,
    Script,
    Image,
    Font,
    Object,
    Xmlhttprequest,
    Ping,
    CspReport,
    Media,
    Websocket,
    Webtransport,
    Webbundle,
    Other,
}

/// What an extension learns about a request before it is sent.
#[derive(Clone, Debug)]
pub struct RequestDetails {
    /// The URL about to be fetched.
    pub url: Url,
    /// The HTTP method, upper case.
    pub method: String,
    pub resource_type: ResourceType,
    /// The URL of the document that started the request, if there is one.
    pub initiator: Option<Url>,
    /// Whether the request goes to a different site than its initiator.
    /// `None` when there is no initiator. The caller works this out, because
    /// it holds the public suffix list.
    pub is_third_party: Option<bool>,
}

impl RequestDetails {
    /// The request's host, lower case, or `""` for a URL without one.
    pub(crate) fn host(&self) -> &str {
        self.url.host_str().unwrap_or("")
    }

    /// The initiator's host, if there is an initiator with a host.
    pub(crate) fn initiator_host(&self) -> Option<&str> {
        self.initiator.as_ref().and_then(Url::host_str)
    }
}

/// Whether `host` is `domain` or one of its subdomains.
pub(crate) fn host_is_within(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.');
    host.eq_ignore_ascii_case(domain) ||
        (host.len() > domain.len() &&
            host.as_bytes()[host.len() - domain.len() - 1] == b'.' &&
            host[host.len() - domain.len()..].eq_ignore_ascii_case(domain))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_is_within_matches_domain_and_subdomains_only() {
        assert!(host_is_within("example.com", "example.com"));
        assert!(host_is_within("ads.example.com", "example.com"));
        assert!(host_is_within("ADS.Example.com", "example.com"));
        assert!(!host_is_within("badexample.com", "example.com"));
        assert!(!host_is_within("example.com.evil", "example.com"));
        assert!(!host_is_within("com", "example.com"));
    }
}
