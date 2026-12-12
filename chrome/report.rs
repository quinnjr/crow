/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reporting a page that doesn't work in Satellite, as a GitHub issue.
//!
//! This only builds the address of a prefilled issue form. The user reviews and
//! submits it on GitHub, with their own account, so Satellite needs no credentials.

use url::Url;

const NEW_ISSUE_URL: &str = "https://github.com/quinnjr/satellite/issues/new";

/// The form in `.github/ISSUE_TEMPLATE`. The query parameters below are its field ids.
const TEMPLATE: &str = "broken_page.yml";

/// The longest page address to put in a report. GitHub refuses very long requests.
const MAX_PAGE_URL_LENGTH: usize = 2000;

/// Whether there is a web page at `url` that can be reported.
pub(crate) fn can_report(url: Option<&Url>) -> bool {
    url.is_some_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// The address of a GitHub issue form filled in for the page at `page`, or `None` if
/// it is not a web page.
pub(crate) fn issue_url(page: &Url) -> Option<Url> {
    if !can_report(Some(page)) {
        return None;
    }
    let host = page.host_str()?;
    let mut issue = Url::parse(NEW_ISSUE_URL).ok()?;
    issue
        .query_pairs_mut()
        .append_pair("template", TEMPLATE)
        .append_pair("title", &format!("Broken page: {host}"))
        .append_pair("url", public_url(page).as_str())
        .append_pair("version", env!("CARGO_PKG_VERSION"))
        .append_pair(
            "platform",
            &format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        );
    Some(issue)
}

/// `page` without the parts that often hold private data, such as passwords, session
/// tokens and search terms, because issues are public.
fn public_url(page: &Url) -> Url {
    let mut url = page.clone();
    // These only fail for URLs that can't have credentials.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_query(None);
    url.set_fragment(None);
    if url.as_str().len() > MAX_PAGE_URL_LENGTH {
        url.set_path("/");
    }
    url
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn fields(page: &str) -> HashMap<String, String> {
        issue_url(&Url::parse(page).unwrap())
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect()
    }

    #[test]
    fn fills_in_the_issue_form() {
        let issue = issue_url(&Url::parse("https://example.com/a").unwrap()).unwrap();
        assert!(
            issue
                .as_str()
                .starts_with("https://github.com/quinnjr/satellite/issues/new?")
        );

        let fields = fields("https://example.com/a");
        assert_eq!(fields["title"], "Broken page: example.com");
        assert_eq!(fields["url"], "https://example.com/a");
        assert_eq!(fields["version"], env!("CARGO_PKG_VERSION"));
        assert!(fields["platform"].contains(std::env::consts::OS));
    }

    #[test]
    fn fields_exist_in_the_issue_form() {
        let form = include_str!("../.github/ISSUE_TEMPLATE/broken_page.yml");
        for field in fields("https://example.com/").into_keys() {
            // These two are GitHub's own parameters, not fields of the form.
            if field != "template" && field != "title" {
                assert!(form.contains(&format!("id: {field}\n")), "no field {field}");
            }
        }
    }

    #[test]
    fn leaves_out_private_parts_of_the_address() {
        let issue =
            issue_url(&Url::parse("https://user:pw@example.com:8443/a?token=secret#frag").unwrap())
                .unwrap();
        for private in ["user", "pw", "secret", "frag"] {
            assert!(!issue.as_str().contains(private), "{private} in {issue}");
        }
        assert_eq!(
            fields("https://user:pw@example.com:8443/a?token=secret#frag")["url"],
            "https://example.com:8443/a"
        );
    }

    #[test]
    fn page_addresses_cannot_add_fields() {
        let fields = fields("https://example.com/a&title=other&labels=x");
        assert_eq!(fields["title"], "Broken page: example.com");
        assert!(!fields.contains_key("labels"));
    }

    #[test]
    fn shortens_very_long_addresses() {
        let page = format!("https://example.com/{}", "a".repeat(MAX_PAGE_URL_LENGTH));
        assert_eq!(fields(&page)["url"], "https://example.com/");
    }

    #[test]
    fn only_web_pages_can_be_reported() {
        assert!(!can_report(None));
        for page in ["about:blank", "file:///home/me/a.html", "data:text/html,a"] {
            let page = Url::parse(page).unwrap();
            assert!(!can_report(Some(&page)));
            assert!(issue_url(&page).is_none());
        }
    }
}
