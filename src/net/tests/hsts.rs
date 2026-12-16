/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Duration as StdDuration;

use base64::Engine;
use headers::{HeaderMapExt, StrictTransportSecurity};
use http::HeaderMap;
use satellite::config::prefs::Preferences;
use satellite::embedder_traits::resources::ResourceBytes;
use satellite::net::hsts::{HstsEntry, HstsList, HstsPreloadList};
use satellite::net_traits::IncludeSubdomains;
use satellite::url::ServoUrl;

use crate::set_preferences;

#[test]
fn test_hsts_entry_is_not_expired_when_it_has_no_expires_at() {
    let entry = HstsEntry {
        host: "example.com".to_owned(),
        include_subdomains: false,
        expires_at: None,
    };

    assert!(!entry.is_expired());
}

#[test]
fn test_hsts_entry_is_expired_when_it_has_reached_its_max_age() {
    let entry = HstsEntry {
        host: "example.com".to_owned(),
        include_subdomains: false,
        expires_at: Some(NonZeroU64::new(1).unwrap()),
    };

    assert!(entry.is_expired());
}

#[test]
fn test_hsts_entry_cant_be_created_with_ipv6_address_as_host() {
    let entry = HstsEntry::new(
        "2001:0db8:0000:0000:0000:ff00:0042:8329".to_owned(),
        IncludeSubdomains::NotIncluded,
        None,
    );

    assert!(entry.is_none(), "able to create HstsEntry with IPv6 host");
}

#[test]
fn test_hsts_entry_cant_be_created_with_ipv4_address_as_host() {
    let entry = HstsEntry::new("4.4.4.4".to_owned(), IncludeSubdomains::NotIncluded, None);

    assert!(entry.is_none(), "able to create HstsEntry with IPv4 host");
}

#[test]
fn test_base_domain_in_entries_map() {
    let entries_map = HashMap::new();

    let mut list = HstsList { entries_map };

    list.push(
        HstsEntry::new(
            "servo.example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );
    list.push(
        HstsEntry::new(
            "firefox.example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );
    list.push(
        HstsEntry::new(
            "example.org".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );

    assert_eq!(list.entries_map.len(), 2);
    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 2);
}

#[test]
fn test_push_entry_with_0_max_age_is_not_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                Some(StdDuration::from_secs(500000)),
            )
            .unwrap(),
        ],
    );
    let mut list = HstsList { entries_map };

    list.push(
        HstsEntry::new(
            "example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            Some(StdDuration::ZERO),
        )
        .unwrap(),
    );

    assert!(!list.is_host_secure("example.com"))
}

fn test_push_entry_with_0_max_age_evicts_entry_from_list() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                Some(StdDuration::from_secs(500000)),
            )
            .unwrap(),
        ],
    );
    let mut list = HstsList { entries_map };

    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 1);

    list.push(
        HstsEntry::new(
            "example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            Some(StdDuration::ZERO),
        )
        .unwrap(),
    );
    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 0);
}

#[test]
fn test_push_entry_to_hsts_list_should_not_add_subdomains_whose_superdomain_is_already_matched() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap()],
    );
    let mut list = HstsList { entries_map };

    list.push(
        HstsEntry::new(
            "servo.example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );

    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 1)
}

#[test]
fn test_push_entry_to_hsts_list_should_add_subdomains_whose_superdomain_doesnt_include() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        ],
    );
    let mut list = HstsList { entries_map };

    list.push(
        HstsEntry::new(
            "servo.example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );

    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 2)
}

#[test]
fn test_push_entry_to_hsts_list_should_update_existing_domain_entrys_include_subdomains() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap()],
    );
    let mut list = HstsList { entries_map };

    assert!(list.is_host_secure("servo.example.com"));

    list.push(
        HstsEntry::new(
            "example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );

    assert!(!list.is_host_secure("servo.example.com"))
}

#[test]
fn test_push_entry_to_hsts_list_should_not_create_duplicate_entry() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        ],
    );
    let mut list = HstsList { entries_map };

    list.push(
        HstsEntry::new(
            "example.com".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );

    assert_eq!(list.entries_map.get("example.com").unwrap().len(), 1)
}

#[test]
fn test_push_multiple_entrie_to_hsts_list_should_add_them_all() {
    let mut list = HstsList {
        entries_map: HashMap::new(),
    };

    assert!(!list.is_host_secure("example.com"));
    assert!(!list.is_host_secure("example.org"));

    list.push(HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap());
    list.push(HstsEntry::new("example.org".to_owned(), IncludeSubdomains::Included, None).unwrap());

    assert!(list.is_host_secure("example.com"));
    assert!(list.is_host_secure("example.org"));
}

#[test]
fn test_push_entry_to_hsts_list_should_add_an_entry() {
    let mut list = HstsList {
        entries_map: HashMap::new(),
    };

    assert!(!list.is_host_secure("example.com"));

    list.push(HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap());

    assert!(list.is_host_secure("example.com"));
}

#[test]
fn test_parse_hsts_preload_should_return_none_when_json_invalid() {
    let mock_preload_content = "derp".as_bytes().to_vec();
    assert!(
        HstsPreloadList::from_preload(ResourceBytes::from_vec(mock_preload_content)).is_none(),
        "invalid preload list should not have parsed"
    )
}

#[test]
fn test_parse_hsts_preload_should_decode_host_and_includes_subdomains() {
    // Generated with `fst map --sorted` on a csv of "example.com,0\nexample.org,3"
    let mock_preload_content = base64::engine::general_purpose::STANDARD
        .decode("AwAAAAAAAAAAAAAAAAAAAAAQkMQAEJfHAwABBW9jEQLNws/J0MXqwgIAAAAAAAAAJwAAAAAAAADVOFe6")
        .unwrap();
    let hsts_list =
        HstsPreloadList::from_preload(ResourceBytes::from_vec(mock_preload_content)).unwrap();

    assert!(!hsts_list.is_host_secure("derp"));
    assert!(hsts_list.is_host_secure("example.com"));
    assert!(!hsts_list.is_host_secure("servo.example.com"));
    assert!(hsts_list.is_host_secure("example.org"));
    assert!(hsts_list.is_host_secure("servo.example.org"));
}

#[test]
fn test_hsts_list_with_no_entries_map_does_not_is_host_secure() {
    let hsts_list = HstsList {
        entries_map: HashMap::new(),
    };

    assert!(!hsts_list.is_host_secure("example.com"));
}

#[test]
fn test_hsts_list_with_exact_domain_entry_is_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        ],
    );

    let hsts_list = HstsList { entries_map };

    assert!(hsts_list.is_host_secure("example.com"));
}

#[test]
fn test_hsts_list_with_subdomain_when_include_subdomains_is_true_is_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap()],
    );
    let hsts_list = HstsList { entries_map };

    assert!(hsts_list.is_host_secure("servo.example.com"));
}

#[test]
fn test_hsts_list_with_subdomain_when_include_subdomains_is_false_is_not_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![
            HstsEntry::new(
                "example.com".to_owned(),
                IncludeSubdomains::NotIncluded,
                None,
            )
            .unwrap(),
        ],
    );
    let hsts_list = HstsList { entries_map };

    assert!(!hsts_list.is_host_secure("servo.example.com"));
}

#[test]
fn test_hsts_list_with_subdomain_when_host_is_not_a_subdomain_is_not_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap()],
    );
    let hsts_list = HstsList { entries_map };

    assert!(!hsts_list.is_host_secure("servo-example.com"));
}

#[test]
fn test_hsts_list_with_subdomain_when_host_is_exact_match_is_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry::new("example.com".to_owned(), IncludeSubdomains::Included, None).unwrap()],
    );
    let hsts_list = HstsList { entries_map };

    assert!(hsts_list.is_host_secure("example.com"));
}

#[test]
fn test_hsts_list_with_expired_entry_is_not_is_host_secure() {
    let mut entries_map = HashMap::new();
    entries_map.insert(
        "example.com".to_owned(),
        vec![HstsEntry {
            host: "example.com".to_owned(),
            include_subdomains: false,
            expires_at: Some(NonZeroU64::new(1).unwrap()),
        }],
    );
    let hsts_list = HstsList { entries_map };

    assert!(!hsts_list.is_host_secure("example.com"));
}

/// A preload list of `entries`, each a domain and whether it includes subdomains.
fn preload_list(entries: &[(&str, bool)]) -> HstsPreloadList {
    let mut entries = entries.to_vec();
    entries.sort();
    let mut builder = fst::MapBuilder::memory();
    for (index, (domain, include_subdomains)) in entries.into_iter().enumerate() {
        // The parity of the id says whether the entry includes subdomains.
        let id = 2 * index as u64 + u64::from(include_subdomains);
        builder.insert(domain, id).unwrap();
    }
    HstsPreloadList::from_preload(ResourceBytes::from_vec(builder.into_inner().unwrap())).unwrap()
}

/// An entry for a whole top-level domain covers every host under it, not only the hosts
/// under a registrable domain that has an entry of its own.
#[test]
fn test_preload_entries_for_a_top_level_domain_cover_the_hosts_under_it() {
    let list = preload_list(&[("app", true), ("exact", false), ("example.exact", true)]);
    for host in ["app", "example.app", "www.example.app", "a.b.c.example.app"] {
        assert!(list.is_host_secure(host), "{host}");
    }
    // Without include_subdomains, only the name itself.
    assert!(list.is_host_secure("exact"));
    assert!(!list.is_host_secure("other.exact"));
    assert!(list.is_host_secure("www.example.exact"));
    for host in ["notapp", "app.example", "example.ap", "pp"] {
        assert!(!list.is_host_secure(host), "{host}");
    }
}

/// The real preload list names the `app` and `dev` top-level domains with their subdomains.
#[test]
fn test_the_preload_list_covers_hosts_under_preloaded_top_level_domains() {
    let list = HstsPreloadList::from_servo_preload();
    for host in [
        "example.app",
        "www.example.app",
        "example.dev",
        "www.example.dev",
    ] {
        assert!(list.is_host_secure(host), "{host}");
    }
    // And `HstsList` applies them.
    let mut url = ServoUrl::parse("http://www.example.app/").unwrap();
    HstsList::default().apply_hsts_rules(&mut url);
    assert_eq!(url.as_str(), "https://www.example.app/");
}

/// A trailing dot names the same host, so it can't take a host off the list: not off the
/// preload list, and not off an entry that a header added, with or without the dot.
#[test]
fn test_a_trailing_dot_does_not_take_a_host_off_the_hsts_list() {
    let list = HstsList::default();
    assert!(list.is_host_secure("servo.org."));
    assert!(list.is_host_secure("www.example.app."));
    assert!(!list.is_host_secure("."));

    let mut list = HstsList::default();
    list.push(
        HstsEntry::new(
            "learned.example.".to_owned(),
            IncludeSubdomains::Included,
            None,
        )
        .unwrap(),
    );
    list.push(HstsEntry {
        host: "pushed.example.".to_owned(),
        include_subdomains: false,
        expires_at: None,
    });
    for host in [
        "learned.example",
        "learned.example.",
        "www.learned.example.",
        "pushed.example",
        "pushed.example.",
    ] {
        assert!(list.is_host_secure(host), "{host}");
    }
    assert!(!list.is_host_secure("www.pushed.example."));
}

/// `apply_hsts_rules` upgrades a URL whose host has a trailing dot, as it does the host
/// without one.
#[test]
fn test_apply_hsts_rules_upgrades_a_host_with_a_trailing_dot() {
    let mut list = HstsList::default();
    list.push(
        HstsEntry::new(
            "learned.example".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );
    for (url, upgraded) in [
        ("http://servo.org./", "https://servo.org./"),
        ("ws://servo.org./", "wss://servo.org./"),
        ("http://learned.example./", "https://learned.example./"),
    ] {
        let mut url = ServoUrl::parse(url).unwrap();
        list.apply_hsts_rules(&mut url);
        assert_eq!(url.as_str(), upgraded);
    }
}

/// A `Strict-Transport-Security` header from a host with a trailing dot covers the host
/// without one too.
#[test]
fn test_a_header_from_a_host_with_a_trailing_dot_covers_the_host_without_one() {
    let mut headers = HeaderMap::new();
    headers.typed_insert(StrictTransportSecurity::excluding_subdomains(
        StdDuration::from_secs(31536000),
    ));
    let mut list = HstsList::default();
    list.update_hsts_list_from_response(
        &ServoUrl::parse("https://dotted.example./").unwrap(),
        &headers,
    );
    assert!(list.is_host_secure("dotted.example"));
    assert!(list.is_host_secure("dotted.example."));
    let mut url = ServoUrl::parse("http://dotted.example/").unwrap();
    list.apply_hsts_rules(&mut url);
    assert_eq!(url.as_str(), "https://dotted.example/");
}

#[test]
fn test_preload_hsts_domains_well_formed() {
    let hsts_list = HstsPreloadList::from_servo_preload();
    assert_ne!(hsts_list.len(), 0);
}

/// Apply the rules of an empty HSTS list to `url`, with every request upgraded apart from
/// those to the local network if `local_network` is false.
fn upgrade_with_tls_enforced(url: &str, local_network: bool) -> String {
    upgrade_with_tls_enforced_in(&HstsList::default(), url, local_network)
}

/// Apply the rules of `list` to `url`, as `upgrade_with_tls_enforced` does.
fn upgrade_with_tls_enforced_in(list: &HstsList, url: &str, local_network: bool) -> String {
    upgrade_with_preferences_in(
        list,
        url,
        Preferences {
            network_enforce_tls_enabled: true,
            network_enforce_tls_local_network: local_network,
            ..Preferences::default()
        },
    )
}

/// Apply the rules of `list` to `url` with `preferences`.
fn upgrade_with_preferences_in(list: &HstsList, url: &str, preferences: Preferences) -> String {
    let _preferences = set_preferences(preferences);
    let mut url = ServoUrl::parse(url).unwrap();
    list.apply_hsts_rules(&mut url);
    url.into_string()
}

#[test]
fn test_enforced_tls_can_leave_out_the_local_network() {
    for url in [
        "http://10.1.2.3/",
        "http://172.16.0.1/",
        "http://192.168.1.1:8080/",
        "http://169.254.1.1/",
        "http://[fe80::1]/",
        "http://[fd00::1]/",
        "http://[::ffff:192.168.1.1]/",
        "http://router/",
        "http://printer.local/",
        "http://printer.local./",
        "http://nas.home.arpa/",
        "http://wiki.internal/",
        "ws://192.168.1.1/",
        // Loopback has a preference of its own.
        "http://localhost/",
        "http://localhost./",
        "http://127.0.0.1/",
        "http://0.0.0.0:8000/",
        "http://[::]/",
        "http://[::ffff:127.0.0.1]/",
    ] {
        let unchanged = ServoUrl::parse(url).unwrap().into_string();
        assert_eq!(upgrade_with_tls_enforced(url, false), unchanged);
    }
}

#[test]
fn test_enforced_tls_covers_public_hosts() {
    for url in [
        "example.com",
        "8.8.8.8",
        "172.32.0.1",
        "[2606:4700::1111]",
        "[::ffff:8.8.8.8]",
        // These only look local.
        "192.168.1.1.example.com",
        "local.example.com",
        "printer.local.example.com",
        "notlocal.com",
        // A top-level domain can be a website.
        "ai",
        "ai.",
        // The list names this only as `*.ck`.
        "ck",
    ] {
        for scheme in ["http", "ws"] {
            let upgraded = upgrade_with_tls_enforced(&format!("{scheme}://{url}/"), false);
            assert!(upgraded.starts_with(&format!("{scheme}s://")), "{upgraded}");
        }
    }
}

#[test]
fn test_enforced_tls_covers_the_local_network_by_default() {
    assert!(Preferences::default().network_enforce_tls_local_network);
    assert_eq!(
        upgrade_with_tls_enforced("http://192.168.1.1/", true),
        "https://192.168.1.1/"
    );
}

/// Apply the rules of `list` to `url` with every request upgraded, and with
/// `network_enforce_tls_other_ports` set to `other_ports`.
fn upgrade_on_other_ports_in(list: &HstsList, url: &str, other_ports: bool) -> String {
    upgrade_with_preferences_in(
        list,
        url,
        Preferences {
            network_enforce_tls_enabled: true,
            network_enforce_tls_other_ports: other_ports,
            ..Preferences::default()
        },
    )
}

/// By default, enforced TLS upgrades an address on any port, as the preference says.
#[test]
fn test_enforced_tls_covers_other_ports_by_default() {
    assert!(Preferences::default().network_enforce_tls_other_ports);
    for (url, upgraded) in [
        ("http://example.org:8080/", "https://example.org:8080/"),
        ("http://example.org:443/", "https://example.org/"),
        ("ws://example.org:8080/", "wss://example.org:8080/"),
    ] {
        assert_eq!(upgrade_with_tls_enforced(url, true), upgraded, "{url}");
    }
}

/// Without `network_enforce_tls_other_ports`, enforced TLS leaves an address with a port
/// other than 80 alone: its server rarely serves TLS on that port.
#[test]
fn test_enforced_tls_can_leave_other_ports_alone() {
    let list = HstsList::default();
    for url in [
        "http://example.org:8080/",
        "http://example.org:443/",
        "ws://example.org:8080/",
    ] {
        assert_eq!(upgrade_on_other_ports_in(&list, url, false), url);
    }
    assert_eq!(
        upgrade_on_other_ports_in(&list, "http://example.org:80/a", false),
        "https://example.org/a"
    );
    assert_eq!(
        upgrade_on_other_ports_in(&list, "ws://example.org:80/", false),
        "wss://example.org/"
    );
}

/// The HSTS list upgrades a host on any port, whether enforced TLS covers other ports or
/// not.
#[test]
fn test_hsts_entries_upgrade_other_ports() {
    let mut list = HstsList::default();
    list.push(
        HstsEntry::new(
            "example.org".to_owned(),
            IncludeSubdomains::NotIncluded,
            None,
        )
        .unwrap(),
    );
    for other_ports in [false, true] {
        assert_eq!(
            upgrade_on_other_ports_in(&list, "http://example.org:8080/", other_ports),
            "https://example.org:8080/"
        );
        // So does the preload list, which names `servo.org`.
        assert_eq!(
            upgrade_on_other_ports_in(&list, "http://servo.org:8080/", other_ports),
            "https://servo.org:8080/"
        );
    }
    assert_eq!(
        upgrade_on_other_ports_in(&list, "http://other.example:8080/", false),
        "http://other.example:8080/"
    );
}
