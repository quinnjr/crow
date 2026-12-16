/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::num::NonZeroU64;
use std::sync::LazyLock;
use std::time::Duration;

use fst::{Map, MapBuilder};
use headers::{HeaderMapExt, StrictTransportSecurity};
use http::HeaderMap;
use log::{debug, error, info};
use satellite_macros::MallocSizeOf;
use serde::{Deserialize, Serialize};
use time::UtcDateTime;

use crate::config::pref;
use crate::embedder_traits::resources::{self, Resource, ResourceBytes};
use crate::malloc_size_of::{MallocSizeOf, MallocSizeOfOps};
use crate::net_traits::IncludeSubdomains;
use crate::net_traits::pub_domains::reg_suffix;
use crate::url::{Host, ServoUrl, is_local_network_host, is_loopback_host};

/// Whether `network_enforce_tls_enabled` leaves `url` alone: its host is one that the
/// preferences leave out, or, without `network_enforce_tls_other_ports`, it names a port
/// other than the default one, 80. A server on another port rarely serves TLS on that same
/// port, so the upgrade would only break it. The HSTS list still upgrades such a URL.
fn is_exempt_from_tls(url: &ServoUrl) -> bool {
    // `port` is `None` for the scheme's default port, even when the URL names it.
    if !pref!(network_enforce_tls_other_ports) && url.port().is_some_and(|port| port != 80) {
        return true;
    }
    let Some(host) = url.host() else {
        return false;
    };
    let is_loopback = is_loopback_host(&host);
    let is_onion = matches!(&host, Host::Domain(domain) if domain.ends_with(".onion"));
    (is_loopback && !pref!(network_enforce_tls_localhost)) ||
        (is_onion && !pref!(network_enforce_tls_onion)) ||
        (!is_loopback &&
            !pref!(network_enforce_tls_local_network) &&
            is_local_network_host(&host))
}

/// `host` without the one trailing dot that makes a domain fully qualified. `servo.org.`
/// names the same host as `servo.org`, so the HSTS list must treat them the same, or a URL
/// with the dot would escape the upgrade and the hard fail on certificate errors.
fn without_trailing_dot(host: &str) -> &str {
    match host.strip_suffix('.') {
        Some(stripped) if !stripped.is_empty() => stripped,
        _ => host,
    }
}

#[derive(Clone, Debug, Deserialize, MallocSizeOf, Serialize)]
pub struct HstsEntry {
    pub host: String,
    pub include_subdomains: bool,
    // Nonzero to allow for memory optimization
    pub expires_at: Option<NonZeroU64>,
}

// Zero and negative times are all expired
fn unix_timestamp_to_nonzerou64(timestamp: i64) -> NonZeroU64 {
    if timestamp <= 0 {
        NonZeroU64::new(1).unwrap()
    } else {
        NonZeroU64::new(timestamp.try_into().unwrap()).unwrap()
    }
}

impl HstsEntry {
    pub fn new(
        host: String,
        subdomains: IncludeSubdomains,
        max_age: Option<Duration>,
    ) -> Option<HstsEntry> {
        let expires_at = max_age.map(|duration| {
            unix_timestamp_to_nonzerou64((UtcDateTime::now() + duration).unix_timestamp())
        });
        if host.parse::<Ipv4Addr>().is_ok() || host.parse::<Ipv6Addr>().is_ok() {
            None
        } else {
            Some(HstsEntry {
                host: without_trailing_dot(&host).to_owned(),
                include_subdomains: (subdomains == IncludeSubdomains::Included),
                expires_at,
            })
        }
    }

    pub fn is_expired(&self) -> bool {
        match self.expires_at {
            Some(timestamp) => {
                unix_timestamp_to_nonzerou64(UtcDateTime::now().unix_timestamp()) >= timestamp
            },
            _ => false,
        }
    }

    fn matches_domain(&self, host: &str) -> bool {
        self.host == host
    }

    fn matches_subdomain(&self, host: &str) -> bool {
        host.ends_with(&format!(".{}", self.host))
    }
}

#[derive(Clone, Debug, Default, Deserialize, MallocSizeOf, Serialize)]
pub struct HstsList {
    // Map from base domains to a list of entries that are subdomains of base domain
    pub entries_map: HashMap<String, Vec<HstsEntry>>,
}

/// Represents the portion of the HSTS list that comes from the preload list
/// it is split out to allow sharing between the private and public http state
/// as well as potentially swpaping out the underlying type to something immutable
/// and more efficient like FSTs or DAFSA/DAWGs.
/// The FST map file is checked in. This fork has no command that generates a new version of it.
/// `T` is the backing store.
#[derive(Debug)]
pub struct HstsPreloadList(fst::Map<ResourceBytes>);

impl HstsPreloadList {
    fn get(&self, domain: &str) -> Option<u64> {
        self.0.get(domain)
    }

    #[expect(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl MallocSizeOf for HstsPreloadList {
    fn size_of(&self, ops: &mut crate::malloc_size_of::MallocSizeOfOps) -> usize {
        self.0.as_fst().as_inner().size_of(ops)
    }
}

static PRELOAD_LIST_ENTRIES: LazyLock<HstsPreloadList> =
    LazyLock::new(HstsPreloadList::from_servo_preload);

pub fn hsts_preload_size_of(ops: &mut MallocSizeOfOps) -> usize {
    PRELOAD_LIST_ENTRIES.size_of(ops)
}

impl HstsPreloadList {
    /// Create an `HstsList` from the bytes of a JSON preload file.
    pub fn from_preload(preload_content: ResourceBytes) -> Option<HstsPreloadList> {
        Map::new(preload_content).map(HstsPreloadList).ok()
    }

    pub fn from_servo_preload() -> HstsPreloadList {
        debug!("Intializing HSTS Preload list");
        let map_bytes = resources::read_bytes(Resource::HstsPreloadList);

        HstsPreloadList::from_preload(map_bytes).unwrap_or_else(|| {
            error!("HSTS preload file is invalid. Setting HSTS list to default values");
            let list = MapBuilder::memory()
                .into_map()
                .map_data(ResourceBytes::from_vec)
                .expect("Should always be valid");

            HstsPreloadList(list)
        })
    }

    /// Whether the preload list covers `host`: it names the host, or a domain that the host
    /// is under with `include_subdomains`. Every suffix of the host is checked, down to its
    /// top-level domain, since the list names whole top-level domains too, such as `app`.
    pub fn is_host_secure(&self, host: &str) -> bool {
        let host = without_trailing_dot(host);
        let suffix_starts = std::iter::once(0).chain(
            host.match_indices('.')
                .map(|(index, _)| index + 1)
                .filter(|start| *start < host.len()),
        );
        for start in suffix_starts {
            let domain_to_test = &host[start..];
            if self.get(domain_to_test).is_some_and(|id| {
                // The FST map ids were constructed such that the parity represents the includeSubdomain flag
                id % 2 == 1 || start == 0
            }) {
                return true;
            }
        }
        false
    }
}

impl HstsList {
    /// Whether `host` is on the list, from the preload list or a header. A trailing dot
    /// doesn't matter.
    pub fn is_host_secure(&self, host: &str) -> bool {
        let host = without_trailing_dot(host);
        if PRELOAD_LIST_ENTRIES.is_host_secure(host) {
            info!("{host} is in the preload list");
            return true;
        }

        let base_domain = reg_suffix(host);
        self.entries_map.get(base_domain).is_some_and(|entries| {
            entries.iter().filter(|e| !e.is_expired()).any(|e| {
                if e.include_subdomains {
                    e.matches_subdomain(host) || e.matches_domain(host)
                } else {
                    e.matches_domain(host)
                }
            })
        })
    }

    fn has_domain(&self, host: &str, base_domain: &str) -> bool {
        self.entries_map
            .get(base_domain)
            .is_some_and(|entries| entries.iter().any(|e| e.matches_domain(host)))
    }

    fn has_subdomain(&self, host: &str, base_domain: &str) -> bool {
        self.entries_map.get(base_domain).is_some_and(|entries| {
            entries
                .iter()
                .any(|e| e.include_subdomains && e.matches_subdomain(host))
        })
    }

    pub fn push(&mut self, mut entry: HstsEntry) {
        // An entry made without `HstsEntry::new` may still have the dot.
        entry.host = without_trailing_dot(&entry.host).to_owned();
        let base_domain = reg_suffix(&entry.host);
        let have_domain = self.has_domain(&entry.host, base_domain);
        let have_subdomain = self.has_subdomain(&entry.host, base_domain);

        let entries = self.entries_map.entry(base_domain.to_owned()).or_default();
        if !have_domain && !have_subdomain {
            entries.push(entry);
        } else if !have_subdomain {
            for e in entries.iter_mut() {
                if e.matches_domain(&entry.host) {
                    e.include_subdomains = entry.include_subdomains;
                    e.expires_at = entry.expires_at;
                }
            }
        }
        entries.retain(|e| !e.is_expired());
    }

    /// Step 10 of <https://fetch.spec.whatwg.org/#concept-main-fetch>.
    pub fn apply_hsts_rules(&self, url: &mut ServoUrl) {
        if url.scheme() != "http" && url.scheme() != "ws" {
            return;
        }

        let upgrade_scheme = (pref!(network_enforce_tls_enabled) && !is_exempt_from_tls(url)) ||
            url.domain()
                .is_some_and(|domain| self.is_host_secure(domain));

        if upgrade_scheme {
            let upgraded_scheme = match url.scheme() {
                "ws" => "wss",
                _ => "https",
            };
            url.as_mut_url().set_scheme(upgraded_scheme).unwrap();
        }
    }

    pub fn update_hsts_list_from_response(&mut self, url: &ServoUrl, headers: &HeaderMap) {
        if url.scheme() != "https" && url.scheme() != "wss" {
            return;
        }

        if let Some(header) = headers.typed_get::<StrictTransportSecurity>() &&
            let Some(host) = url.domain()
        {
            let include_subdomains = if header.include_subdomains() {
                IncludeSubdomains::Included
            } else {
                IncludeSubdomains::NotIncluded
            };

            if let Some(entry) =
                HstsEntry::new(host.to_owned(), include_subdomains, Some(header.max_age()))
            {
                info!("adding host {} to the strict transport security list", host);
                info!("- max-age {}", header.max_age().as_secs());
                if header.include_subdomains() {
                    info!("- includeSubdomains");
                }

                self.push(entry);
            }
        }
    }
}
