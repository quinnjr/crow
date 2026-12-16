/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The two editions of the browser, and what each one refuses to do.
//!
//! [`Edition::Everyday`] is for people who don't write software. A scammer on the
//! phone can talk someone through any setting or warning, so it has no developer tools
//! to turn on: they are not in the program. [`Edition::Developer`] has them.
//!
//! The edition is chosen when the program is built, with the `dev-tools` feature, and
//! nothing at run time changes it. `docs/superpowers/specs/2026-12-12-browser-editions-design.md`
//! has the reasoning.

use satellite::Preferences;
use satellite::url::{is_local_network_host, is_loopback_host};
use url::Url;

// Cargo merges the features of everything it builds together, so building this program
// along with another one could add a devtools server to it. Fail that build. Tests are
// built together with the engine's own, which need devtools, and are not shipped.
#[cfg(not(any(test, feature = "dev-tools")))]
const _: () = assert!(
    !satellite::REMOTE_CONTROL_BUILT_IN,
    "Satellite without `dev-tools` must not contain a devtools or WebDriver server. \
     Build it by itself, with `-p satellite-chrome`."
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edition {
    Everyday,
    Developer,
}

/// Why an address was refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotAnAddress,
    /// A `javascript:` URL.
    Script,
    /// Any other scheme that the edition doesn't open.
    UnsupportedScheme,
    /// A web address with a user name or password in it.
    Credentials,
}

impl Refusal {
    pub(crate) fn message(&self) -> &'static str {
        match self {
            Self::NotAnAddress => {
                "That doesn't look like a web address. Try something like example.com."
            },
            Self::Script => {
                "That is computer code, not a web address, so Satellite didn't open it. If someone \
                 asked you to paste it here, they may be trying to get into your accounts."
            },
            Self::UnsupportedScheme => {
                "Satellite only opens website addresses and files on this computer."
            },
            Self::Credentials => {
                "That address has a user name or password in it, which is a common trick to \
                 hide where it really goes, so Satellite didn't open it."
            },
        }
    }
}

impl Edition {
    pub(crate) const CURRENT: Self = if cfg!(feature = "dev-tools") {
        Self::Developer
    } else {
        Self::Everyday
    };

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Everyday => "Satellite",
            Self::Developer => "Satellite Developer Edition",
        }
    }

    /// The engine preferences of this edition.
    pub(crate) fn preferences(self) -> Preferences {
        // Everything goes over HTTPS, apart from this computer, the local network and
        // addresses with a port other than 80, whose servers rarely serve TLS on that port.
        // A host on the HSTS list is upgraded on any port.
        let preferences = Preferences {
            network_enforce_tls_enabled: true,
            network_enforce_tls_local_network: false,
            network_enforce_tls_other_ports: false,
            network_file_urls_from_web_enabled: false,
            ..Preferences::default()
        };
        match self {
            Self::Everyday => Preferences {
                // Routers and printers often make their own certificate.
                network_certificate_error_override_enabled: false,
                network_certificate_error_override_local_enabled: true,
                network_cookies_block_third_party: true,
                ..preferences
            },
            Self::Developer => {
                #[cfg(feature = "dev-tools")]
                let preferences = {
                    let mut preferences = preferences;
                    crate::devtools::apply_environment(&mut preferences);
                    preferences
                };
                preferences
            },
        }
    }

    /// Turn what the user typed in the location bar into a URL. Text without a scheme
    /// that looks like a host gets `https://`, or `http://` on the local network.
    pub(crate) fn parse_location(self, input: &str) -> Result<Url, Refusal> {
        let input = input.trim();
        if let Ok(url) = Url::parse(input) {
            match (url.scheme(), self) {
                ("http" | "https", _) => return refuse_credentials(url),
                ("about", Self::Developer) => return Ok(url),
                ("about", Self::Everyday) if url.path() == "blank" => return Ok(url),
                ("data", Self::Developer) => return Ok(url),
                // With a host, this would be a file on another computer.
                ("file", _) if !url.has_host() => return Ok(url),
                // Browsers that run these from the location bar let a pasted line of
                // text act as the user on the site they have open.
                ("javascript", _) => return Err(Refusal::Script),
                ("about" | "data" | "file", _) => return Err(Refusal::UnsupportedScheme),
                _ if url.has_host() => return Err(Refusal::UnsupportedScheme),
                // `localhost:8000` parses as a URL with the scheme `localhost`.
                _ if is_host_and_port(input) => {},
                // Anything else, such as `mailto:me@example.com`, is not a web address.
                // With `https://` in front, `paypal.com:signin@evil.com` would open
                // `evil.com`.
                _ => return Err(Refusal::UnsupportedScheme),
            }
        }
        if input.is_empty() || input.contains(char::is_whitespace) {
            return Err(Refusal::NotAnAddress);
        }
        let with_scheme =
            |scheme| Url::parse(&format!("{scheme}://{input}")).map_err(|_| Refusal::NotAnAddress);
        let http = with_scheme("http")?;
        // Development servers on this computer rarely have a certificate either.
        let is_local = http
            .host()
            .is_some_and(|host| is_loopback_host(&host) || is_local_network_host(&host));
        if is_local && http.port() != Some(443) {
            refuse_credentials(http)
        } else {
            refuse_credentials(with_scheme("https")?)
        }
    }

    /// Whether a navigation of the webview at `current`, or of a frame inside it, to
    /// `target` may go ahead. `from_file_page` says whether a `file:` page started it,
    /// which may be another webview's page. This is not asked about addresses that the
    /// user typed.
    pub(crate) fn allows_page_to_navigate(
        self,
        current: Option<&Url>,
        target: &Url,
        is_main_frame: bool,
        from_file_page: bool,
    ) -> bool {
        // Reloading the page is not opening anything new: the user typed a `data:` one.
        let is_reload = current == Some(target);
        match target.scheme() {
            "http" | "https" | "about" => true,
            // A page that fills the window from a `data:` URL has no site behind it, which
            // suits fake sign-in pages. Other browsers refuse these too.
            "data" => !is_main_frame || is_reload,
            // So does a `blob:` URL made by a page without a site, such as a `data:` frame.
            "blob" => !is_main_frame || is_reload || target.origin().is_tuple(),
            // A website has no business with the user's files. Reloading a file that showed
            // an error page is the user's reload: that page's origin is not the file's.
            "file" => from_file_page || (is_main_frame && is_reload),
            _ => self == Self::Developer,
        }
    }
}

/// Refuse a typed web address with a user name or password, which is almost always a
/// trick: `https://paypal.com@evil.com/` opens `evil.com`.
fn refuse_credentials(url: Url) -> Result<Url, Refusal> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Refusal::Credentials);
    }
    Ok(url)
}

/// Whether `input` is a host and a port, such as `localhost:8000` or `router:8080/a`: a
/// name, a colon and digits, then nothing or a path, query or fragment.
fn is_host_and_port(input: &str) -> bool {
    let Some((_, rest)) = input.split_once(':') else {
        return false;
    };
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    digits > 0 && (rest[digits..].is_empty() || rest[digits..].starts_with(['/', '?', '#']))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITIONS: [Edition; 2] = [Edition::Everyday, Edition::Developer];

    #[track_caller]
    fn assert_opens(edition: Edition, input: &str, url: &str) {
        assert_eq!(
            edition.parse_location(input).as_ref().map(Url::as_str),
            Ok(url),
            "{edition:?}"
        );
    }

    #[track_caller]
    fn assert_refuses(edition: Edition, input: &str, refusal: Refusal) {
        assert_eq!(
            edition.parse_location(input),
            Err(refusal),
            "{edition:?}: {input}"
        );
    }

    #[test]
    fn opens_web_addresses() {
        for edition in EDITIONS {
            assert_opens(edition, "http://example.com/a?b", "http://example.com/a?b");
            assert_opens(edition, "  servo.org ", "https://servo.org/");
            assert_opens(edition, "about:blank", "about:blank");
        }
    }

    #[test]
    fn local_addresses_default_to_http() {
        for edition in EDITIONS {
            assert_opens(edition, "192.168.1.1", "http://192.168.1.1/");
            assert_opens(edition, "printer.local:631/a", "http://printer.local:631/a");
            assert_opens(edition, "router", "http://router/");
            assert_opens(edition, "localhost:8000", "http://localhost:8000/");
            assert_opens(edition, "0.0.0.0:8000", "http://0.0.0.0:8000/");
            // A top-level domain can be a website.
            assert_opens(edition, "ai", "https://ai/");
            assert_opens(edition, "192.168.1.1:443", "https://192.168.1.1/");
            assert_opens(edition, "https://192.168.1.1", "https://192.168.1.1/");
            assert_opens(edition, "8.8.8.8", "https://8.8.8.8/");
        }
    }

    #[test]
    fn refuses_text_that_is_not_an_address() {
        for edition in EDITIONS {
            assert_refuses(edition, "", Refusal::NotAnAddress);
            assert_refuses(edition, "hello world", Refusal::NotAnAddress);
        }
    }

    #[test]
    fn refuses_scripts() {
        for edition in EDITIONS {
            for input in [
                "javascript:alert(1)",
                " JavaScript:alert(document.cookie)",
                // URL parsers drop tabs and newlines.
                "java\nscript:alert(1)",
                "java\tscript:alert(1)",
                // This one has a host, and runs what follows the line break.
                "javascript://example.com/%0aalert(1)",
            ] {
                assert_refuses(edition, input, Refusal::Script);
            }
        }
    }

    #[test]
    fn opens_files_on_this_computer_only() {
        for edition in EDITIONS {
            assert_opens(edition, "file:///a.html", "file:///a.html");
            assert_refuses(edition, "file://host/a.html", Refusal::UnsupportedScheme);
        }
    }

    #[test]
    fn only_the_developer_edition_opens_data_and_diagnostics() {
        for url in ["data:text/html,hi", "data://text/html,hi", "about:memory"] {
            assert_refuses(Edition::Everyday, url, Refusal::UnsupportedScheme);
        }
        assert_opens(Edition::Developer, "data:text/html,hi", "data:text/html,hi");
        assert_opens(Edition::Developer, "about:memory", "about:memory");
    }

    #[test]
    fn refuses_other_schemes() {
        for edition in EDITIONS {
            assert_refuses(edition, "ftp://example.com/", Refusal::UnsupportedScheme);
        }
    }

    /// Text with a scheme and no host is not a web address, unless it is a host and port.
    #[test]
    fn refuses_schemes_without_a_host() {
        for edition in EDITIONS {
            for input in [
                // With `https://` in front, this opens evil.com.
                "paypal.com:signin@evil.com",
                "localhost:8000@evil.com",
                "mailto:me@example.com",
                "tel:+15555550100",
                "example.com:",
            ] {
                assert_refuses(edition, input, Refusal::UnsupportedScheme);
            }
            assert_opens(edition, "localhost:8000", "http://localhost:8000/");
            assert_opens(edition, "router:8080/a", "http://router:8080/a");
            assert_opens(edition, "router:8080?a#b", "http://router:8080/?a#b");
            assert_opens(edition, "example.com:8443", "https://example.com:8443/");
        }
    }

    /// A user name or password in a typed address hides where it goes.
    #[test]
    fn refuses_credentials() {
        for edition in EDITIONS {
            for input in [
                "https://user@example.com",
                "http://paypal.com:signin@evil.com/",
                "https://:secret@example.com/",
                "paypal.com@evil.com",
                "user@192.168.1.1",
            ] {
                assert_refuses(edition, input, Refusal::Credentials);
            }
        }
    }

    #[test]
    fn pages_cannot_open_files_or_top_level_data() {
        let url = |url| Url::parse(url).unwrap();
        let site = url("https://example.com/");
        let file = url("file:///a.html");
        for edition in EDITIONS {
            let allows = |target: &Url, main| {
                edition.allows_page_to_navigate(Some(&site), target, main, false)
            };
            assert!(allows(&url("https://servo.org/"), true));
            assert!(allows(&url("data:text/html,hi"), false));
            assert!(!allows(&url("data:text/html,hi"), true));
            assert!(!allows(&file, true));
            assert!(!allows(&file, false));
            assert!(edition.allows_page_to_navigate(Some(&file), &file, true, false));
            assert!(allows(&url("blob:https://example.com/1"), true));
            assert!(allows(&url("blob:null/1"), false));
            assert!(!allows(&url("blob:null/1"), true));
        }
        // Developer Edition opens the `data:` addresses that the user types, and reloads them.
        let data = url("data:text/html,hi");
        assert!(Edition::Developer.allows_page_to_navigate(Some(&data), &data, true, false));
        assert!(!Edition::Everyday.allows_page_to_navigate(
            Some(&site),
            &url("odd:x"),
            true,
            false
        ));
    }

    #[test]
    fn file_pages_open_files_in_any_webview() {
        let url = |url| Url::parse(url).unwrap();
        let file = url("file:///docs/b.html");
        let blank = url("about:blank");
        let site = url("https://example.com/");
        for edition in EDITIONS {
            // A link with `target=_blank`, or `window.open`, navigates a new webview.
            for current in [None, Some(&blank)] {
                assert!(edition.allows_page_to_navigate(current, &file, true, true));
                assert!(!edition.allows_page_to_navigate(current, &file, true, false));
            }
            // A web page in a frame of a file page is still a web page.
            let other = url("file:///docs/index.html");
            assert!(!edition.allows_page_to_navigate(Some(&other), &file, false, false));
            assert!(edition.allows_page_to_navigate(Some(&other), &file, false, true));
            // Only the main frame's own address counts as a reload.
            assert!(!edition.allows_page_to_navigate(Some(&file), &file, false, false));
            assert!(!edition.allows_page_to_navigate(Some(&site), &file, true, false));
        }
    }

    #[test]
    fn everyday_preferences_are_hardened() {
        for edition in EDITIONS {
            let preferences = edition.preferences();
            assert!(preferences.network_enforce_tls_enabled);
            assert!(!preferences.network_enforce_tls_local_network);
            assert!(!preferences.network_enforce_tls_other_ports);
            assert!(!preferences.network_file_urls_from_web_enabled);
        }
        let preferences = Edition::Everyday.preferences();
        assert!(!preferences.devtools_server_enabled);
        assert!(!preferences.network_certificate_error_override_enabled);
        assert!(preferences.network_certificate_error_override_local_enabled);
        assert!(preferences.network_cookies_block_third_party);
    }

    #[test]
    fn the_feature_selects_the_edition() {
        let expected = if cfg!(feature = "dev-tools") {
            Edition::Developer
        } else {
            Edition::Everyday
        };
        assert_eq!(Edition::CURRENT, expected);
    }
}
