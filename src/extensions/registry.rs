/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Installed extensions, and the verdict on one request.

use std::cmp::{Ordering, Reverse};
use std::fmt;
use std::sync::Arc;

use log::debug;
use url::Url;

use crate::dnr::{PreparedRequest, RuleOutcome, Ruleset};
use crate::manifest::{Manifest, Permission};
use crate::package::ExtensionPackage;
use crate::request::{RequestDetails, is_allowed_redirect, is_extension_visible_scheme};
use crate::web_request::{BeforeRequestListener, BlockingResponse, RequestFilter};

/// Identifies an installed extension for this session.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ExtensionId(u32);

/// What should happen to a request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Verdict {
    Allow,
    Block { by: ExtensionId },
    Redirect { to: Url, by: ExtensionId },
}

#[derive(Debug, Eq, PartialEq)]
pub enum RegistryError {
    UnknownExtension(ExtensionId),
    /// A package older than the installed version of the same extension.
    Downgrade {
        installed: String,
        offered: String,
    },
    /// A ruleset given at install time that the manifest does not list.
    UnknownRuleset(String),
    /// A listener needs `webRequest`, and `webRequestBlocking` to block.
    MissingPermission(&'static str),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::UnknownExtension(id) => write!(f, "no extension {id:?}"),
            RegistryError::Downgrade { installed, offered } => {
                write!(
                    f,
                    "version {offered} is older than the installed {installed}"
                )
            },
            RegistryError::UnknownRuleset(id) => {
                write!(f, "ruleset {id:?} is not in the manifest")
            },
            RegistryError::MissingPermission(permission) => {
                write!(f, "the extension lacks the {permission} permission")
            },
        }
    }
}

impl std::error::Error for RegistryError {}

struct Listener {
    filter: RequestFilter,
    callback: Arc<dyn BeforeRequestListener>,
}

struct InstalledExtension {
    id: ExtensionId,
    /// The Chrome extension id, for an extension installed from a package.
    chrome_id: Option<String>,
    name: String,
    manifest: Manifest,
    /// Enabled static rulesets, by id.
    rulesets: Vec<(String, Ruleset)>,
    listeners: Vec<Listener>,
}

/// What an embedder sees of an installed extension.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionSummary {
    pub id: ExtensionId,
    pub chrome_id: Option<String>,
    pub name: String,
    pub version: String,
    /// Rules in the enabled rulesets.
    pub rule_count: usize,
    /// Rules in the enabled rulesets that could not be loaded.
    pub skipped_rule_count: usize,
}

/// The extensions installed in a browser session.
#[derive(Default)]
pub struct ExtensionRegistry {
    extensions: Vec<InstalledExtension>,
    next_id: u32,
}

impl ExtensionRegistry {
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    /// Installs an extension with its rulesets, as `(id, ruleset)` pairs
    /// whose ids appear in the manifest's `rule_resources`. Rulesets the
    /// manifest marks disabled are kept out.
    pub fn install(
        &mut self,
        manifest: Manifest,
        rulesets: Vec<(String, Ruleset)>,
    ) -> Result<ExtensionId, RegistryError> {
        let mut enabled = Vec::new();
        for (ruleset_id, ruleset) in rulesets {
            let resource = manifest
                .rule_resources
                .iter()
                .find(|resource| resource.id == ruleset_id)
                .ok_or_else(|| RegistryError::UnknownRuleset(ruleset_id.clone()))?;
            if resource.enabled {
                enabled.push((ruleset_id, ruleset));
            }
        }
        self.next_id += 1;
        let id = ExtensionId(self.next_id);
        self.extensions.push(InstalledExtension {
            id,
            chrome_id: None,
            name: manifest.name.clone(),
            manifest,
            rulesets: enabled,
            listeners: Vec::new(),
        });
        Ok(id)
    }

    /// Installs an unpacked extension. An extension with the same Chrome id
    /// is replaced in place, keeping its [`ExtensionId`]; its listeners are
    /// dropped, since they belong to the old version's code. A package
    /// older than the installed version is refused, as in Chrome.
    pub fn install_package(
        &mut self,
        package: ExtensionPackage,
    ) -> Result<ExtensionId, RegistryError> {
        if let Some(existing) = self
            .extensions
            .iter()
            .find(|extension| extension.chrome_id.as_deref() == Some(package.id.as_str()))
        {
            let installed = &existing.manifest.version;
            let offered = &package.manifest.version;
            if compare_versions(offered, installed) == Some(Ordering::Less) {
                return Err(RegistryError::Downgrade {
                    installed: installed.clone(),
                    offered: offered.clone(),
                });
            }
        }
        let name = package.display_name();
        let installed = InstalledExtension {
            id: self.find(&package.id).unwrap_or_else(|| {
                self.next_id += 1;
                ExtensionId(self.next_id)
            }),
            chrome_id: Some(package.id),
            name,
            manifest: package.manifest,
            rulesets: package.rulesets,
            listeners: Vec::new(),
        };
        let id = installed.id;
        match self
            .extensions
            .iter_mut()
            .find(|extension| extension.id == id)
        {
            Some(existing) => *existing = installed,
            None => self.extensions.push(installed),
        }
        Ok(id)
    }

    /// The installed extension with Chrome id `chrome_id`.
    pub fn find(&self, chrome_id: &str) -> Option<ExtensionId> {
        self.extensions
            .iter()
            .find(|extension| extension.chrome_id.as_deref() == Some(chrome_id))
            .map(|extension| extension.id)
    }

    /// The installed extensions, in the order they were installed.
    pub fn summaries(&self) -> Vec<ExtensionSummary> {
        self.extensions
            .iter()
            .map(|extension| ExtensionSummary {
                id: extension.id,
                chrome_id: extension.chrome_id.clone(),
                name: extension.name.clone(),
                version: extension.manifest.version.clone(),
                rule_count: extension
                    .rulesets
                    .iter()
                    .map(|(_, ruleset)| ruleset.rules.len())
                    .sum(),
                skipped_rule_count: extension
                    .rulesets
                    .iter()
                    .map(|(_, ruleset)| ruleset.skipped_count())
                    .sum(),
            })
            .collect()
    }

    pub fn uninstall(&mut self, id: ExtensionId) -> Result<(), RegistryError> {
        let before = self.extensions.len();
        self.extensions.retain(|extension| extension.id != id);
        if self.extensions.len() == before {
            return Err(RegistryError::UnknownExtension(id));
        }
        Ok(())
    }

    /// `chrome.webRequest.onBeforeRequest.addListener(listener, filter,
    /// ["blocking"])`.
    pub fn add_blocking_listener(
        &mut self,
        id: ExtensionId,
        filter: RequestFilter,
        listener: Arc<dyn BeforeRequestListener>,
    ) -> Result<(), RegistryError> {
        let extension = self
            .extensions
            .iter_mut()
            .find(|extension| extension.id == id)
            .ok_or(RegistryError::UnknownExtension(id))?;
        if !extension.manifest.has(&Permission::WebRequest) {
            return Err(RegistryError::MissingPermission("webRequest"));
        }
        if !extension.manifest.has(&Permission::WebRequestBlocking) {
            return Err(RegistryError::MissingPermission("webRequestBlocking"));
        }
        extension.listeners.push(Listener {
            filter,
            callback: listener,
        });
        Ok(())
    }

    /// Decides what happens to `request`. Equivalent to
    /// [`ExtensionRegistry::begin`] followed by [`PendingVerdict::finish`].
    pub fn evaluate(&self, request: &RequestDetails) -> Verdict {
        self.begin(request).finish(request)
    }

    /// Applies the `declarativeNetRequest` rules to `request` and picks the
    /// blocking listeners that see it. Call [`PendingVerdict::finish`] after
    /// releasing any lock on the registry: it runs the listeners, which may
    /// be slow or use the registry themselves.
    ///
    /// Only `http`, `https`, `ws` and `wss` requests are seen, as in Chrome.
    /// Across extensions a block wins over an upgrade or redirect, and those
    /// over an allow; between upgrades and redirects of different extensions,
    /// the most recently installed extension wins. Rules go before
    /// listeners, as in Firefox.
    pub fn begin(&self, request: &RequestDetails) -> PendingVerdict {
        let mut pending = PendingVerdict::default();
        if self.extensions.is_empty() || !is_extension_visible_scheme(request.url.scheme()) {
            return pending;
        }
        let prepared = PreparedRequest::new(request);
        let initiator_access = |manifest: &Manifest| {
            request
                .initiator
                .as_ref()
                .is_none_or(|initiator| manifest.has_host_access(initiator))
        };

        for extension in self.extensions.iter().rev() {
            let manifest = &extension.manifest;
            // With only `declarativeNetRequestWithHostAccess`, every action
            // needs host access to the request.
            if !manifest.has(&Permission::DeclarativeNetRequest) &&
                !manifest.has_host_access(&request.url)
            {
                continue;
            }
            let outcome = extension
                .rulesets
                .iter()
                .filter_map(|(_, ruleset)| ruleset.evaluate_prepared(&prepared))
                .min_by_key(|(rule, outcome)| (Reverse(rule.priority), outcome.rank()))
                .map(|(_, outcome)| outcome);
            match outcome {
                Some(RuleOutcome::Block) => {
                    debug!("{:?} blocked {} by rule", extension.id, request.url);
                    pending.decided = Some(Verdict::Block { by: extension.id });
                    return pending;
                },
                Some(RuleOutcome::Upgrade(to)) => {
                    pending.offer_redirect(request, to, extension.id);
                },
                // Redirects need host access to the request and its initiator.
                Some(RuleOutcome::Redirect(to))
                    if manifest.has_host_access(&request.url) && initiator_access(manifest) =>
                {
                    pending.offer_redirect(request, to, extension.id);
                },
                _ => {},
            }
        }

        for extension in self.extensions.iter().rev() {
            // A listener sees only requests its extension has host access to.
            if !extension.manifest.has_host_access(&request.url) {
                continue;
            }
            for listener in &extension.listeners {
                if listener.filter.matches(request) {
                    pending
                        .listeners
                        .push((extension.id, listener.callback.clone()));
                }
            }
        }
        pending
    }
}

/// Compares extension versions: one to four dot-separated integers. `None`
/// if either is not such a version.
fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let parse = |version: &str| -> Option<Vec<u64>> {
        version.split('.').map(|part| part.parse().ok()).collect()
    };
    let (mut a, mut b) = (parse(a)?, parse(b)?);
    let length = a.len().max(b.len());
    a.resize(length, 0);
    b.resize(length, 0);
    Some(a.cmp(&b))
}

/// A verdict decided as far as rules can take it, and the blocking listeners
/// still to ask. See [`ExtensionRegistry::begin`].
#[derive(Default)]
pub struct PendingVerdict {
    decided: Option<Verdict>,
    redirect: Option<(Url, ExtensionId)>,
    listeners: Vec<(ExtensionId, Arc<dyn BeforeRequestListener>)>,
}

impl PendingVerdict {
    /// Whether [`PendingVerdict::finish`] has listeners to run.
    pub fn has_listeners(&self) -> bool {
        self.decided.is_none() && !self.listeners.is_empty()
    }

    /// Keeps the first redirect offered, if it is one Satellite allows. A
    /// redirect to the request's own URL is ignored, as in Chrome, so a rule
    /// that matches its own target does not loop.
    fn offer_redirect(&mut self, request: &RequestDetails, to: Url, by: ExtensionId) {
        if self.redirect.is_none() && to != request.url && is_allowed_redirect(&request.url, &to) {
            self.redirect = Some((to, by));
        }
    }

    /// Runs the listeners and gives the final verdict.
    pub fn finish(mut self, request: &RequestDetails) -> Verdict {
        if let Some(verdict) = self.decided.take() {
            return verdict;
        }
        for (id, listener) in std::mem::take(&mut self.listeners) {
            match listener.on_before_request(request) {
                BlockingResponse::Continue => {},
                BlockingResponse::Cancel => {
                    debug!("{id:?} cancelled {}", request.url);
                    return Verdict::Block { by: id };
                },
                BlockingResponse::Redirect(to) => self.offer_redirect(request, to, id),
            }
        }
        match self.redirect {
            Some((to, by)) => Verdict::Redirect { to, by },
            None => Verdict::Allow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::ResourceType;

    /// A manifest with the given permissions and host permissions. It lists
    /// two rulesets, `on` and `off`, when it may use `declarativeNetRequest`.
    fn manifest(permissions: &str, hosts: &str) -> Manifest {
        let rule_resources = if permissions.contains("declarativeNetRequest") {
            r#","declarative_net_request":{"rule_resources":[
                {"id":"on","enabled":true,"path":"on.json"},
                {"id":"off","enabled":false,"path":"off.json"}]}"#
        } else {
            ""
        };
        Manifest::parse(&format!(
            r#"{{"manifest_version":3,"name":"t","version":"1",
                "permissions":[{permissions}],"host_permissions":[{hosts}]{rule_resources}}}"#
        ))
        .unwrap()
    }

    fn blocker() -> Manifest {
        manifest(
            r#""declarativeNetRequest","webRequest","webRequestBlocking""#,
            r#""<all_urls>""#,
        )
    }

    fn rules(json: &str) -> Ruleset {
        Ruleset::parse(json).unwrap()
    }

    fn request(url: &str) -> RequestDetails {
        RequestDetails {
            url: Url::parse(url).unwrap(),
            method: "GET".into(),
            resource_type: ResourceType::Script,
            initiator: None,
            is_third_party: None,
        }
    }

    const BLOCK_ADS: &str =
        r#"[{"id":1,"action":{"type":"block"},"condition":{"urlFilter":"||ads.example^"}}]"#;

    #[test]
    fn empty_registry_allows() {
        let registry = ExtensionRegistry::default();
        assert!(registry.is_empty());
        assert_eq!(
            registry.evaluate(&request("https://a.example/")),
            Verdict::Allow
        );
    }

    #[test]
    fn enabled_ruleset_blocks_and_disabled_does_not() {
        let mut registry = ExtensionRegistry::default();
        let id = registry
            .install(
                blocker(),
                vec![("off".into(), rules(BLOCK_ADS.replace("ads", "x").as_str()))],
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://x.example/")),
            Verdict::Allow
        );
        registry.uninstall(id).unwrap();
        let id = registry
            .install(blocker(), vec![("on".into(), rules(BLOCK_ADS))])
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://ads.example/a.js")),
            Verdict::Block { by: id }
        );
        assert_eq!(
            registry.install(blocker(), vec![("nope".into(), Ruleset::default())]),
            Err(RegistryError::UnknownRuleset("nope".into()))
        );
    }

    #[test]
    fn blocking_listener_cancels_and_redirects() {
        let mut registry = ExtensionRegistry::default();
        let id = registry.install(blocker(), Vec::new()).unwrap();
        let filter = RequestFilter::new(&["*://*/*"], Some(vec![ResourceType::Script])).unwrap();
        registry
            .add_blocking_listener(
                id,
                filter,
                Arc::new(|details: &RequestDetails| match details.url.path() {
                    "/track.js" => BlockingResponse::Cancel,
                    "/heavy.js" => BlockingResponse::Redirect(
                        Url::parse("https://cdn.example/noop.js").unwrap(),
                    ),
                    _ => BlockingResponse::Continue,
                }),
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://a.example/track.js")),
            Verdict::Block { by: id }
        );
        assert_eq!(
            registry.evaluate(&request("https://a.example/heavy.js")),
            Verdict::Redirect {
                to: Url::parse("https://cdn.example/noop.js").unwrap(),
                by: id
            }
        );
        assert_eq!(
            registry.evaluate(&request("https://a.example/app.js")),
            Verdict::Allow
        );
    }

    #[test]
    fn listener_needs_blocking_permission() {
        let mut registry = ExtensionRegistry::default();
        let id = registry
            .install(manifest(r#""webRequest""#, r#""<all_urls>""#), Vec::new())
            .unwrap();
        let filter = RequestFilter::new(&["<all_urls>"], None).unwrap();
        let result = registry.add_blocking_listener(
            id,
            filter,
            Arc::new(|_: &RequestDetails| BlockingResponse::Cancel),
        );
        assert_eq!(
            result,
            Err(RegistryError::MissingPermission("webRequestBlocking"))
        );
    }

    #[test]
    fn listener_sees_only_hosts_it_has_access_to() {
        let mut registry = ExtensionRegistry::default();
        let id = registry
            .install(
                manifest(
                    r#""webRequest","webRequestBlocking""#,
                    r#""https://only.example/*""#,
                ),
                Vec::new(),
            )
            .unwrap();
        registry
            .add_blocking_listener(
                id,
                RequestFilter::new(&["<all_urls>"], None).unwrap(),
                Arc::new(|_: &RequestDetails| BlockingResponse::Cancel),
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://other.example/")),
            Verdict::Allow
        );
        assert_eq!(
            registry.evaluate(&request("https://only.example/")),
            Verdict::Block { by: id }
        );
    }

    #[test]
    fn newest_extension_wins_redirects_and_unsafe_targets_are_ignored() {
        let mut registry = ExtensionRegistry::default();
        let to = |target: &str| {
            format!(
                r#"[{{"id":1,"action":{{"type":"redirect","redirect":{{"url":"{target}"}}}},
                    "condition":{{"urlFilter":"ads"}}}}]"#
            )
        };
        registry
            .install(
                blocker(),
                vec![("on".into(), rules(&to("https://old.example/")))],
            )
            .unwrap();
        let newer = registry
            .install(
                blocker(),
                vec![("on".into(), rules(&to("https://new.example/")))],
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://ads.example/")),
            Verdict::Redirect {
                to: Url::parse("https://new.example/").unwrap(),
                by: newer
            }
        );
        // A WebSocket request is not redirected to http, nor http to ws.
        assert_eq!(
            registry.evaluate(&request("wss://ads.example/")),
            Verdict::Allow
        );
        // Requests for other schemes are not seen at all.
        assert_eq!(
            registry.evaluate(&request("data:text/plain,ads")),
            Verdict::Allow
        );
    }

    #[test]
    fn redirect_to_the_same_url_is_ignored() {
        let mut registry = ExtensionRegistry::default();
        let same = r#"[{"id":1,"action":{"type":"redirect",
            "redirect":{"url":"https://a.example/x"}},"condition":{"urlFilter":"||a.example^"}}]"#;
        registry
            .install(blocker(), vec![("on".into(), rules(same))])
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://a.example/x")),
            Verdict::Allow
        );
        assert!(matches!(
            registry.evaluate(&request("https://a.example/y")),
            Verdict::Redirect { .. }
        ));
    }

    #[test]
    fn listener_redirects_to_unsafe_targets_are_ignored() {
        let mut registry = ExtensionRegistry::default();
        let id = registry.install(blocker(), Vec::new()).unwrap();
        registry
            .add_blocking_listener(
                id,
                RequestFilter::new(&["<all_urls>"], None).unwrap(),
                Arc::new(|_: &RequestDetails| {
                    BlockingResponse::Redirect(Url::parse("file:///etc/passwd").unwrap())
                }),
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://a.example/")),
            Verdict::Allow
        );
    }

    #[test]
    fn versions() {
        assert_eq!(compare_versions("1.2", "1.10"), Some(Ordering::Less));
        assert_eq!(
            compare_versions("2026.1127.1828", "2026.1127.1828.0"),
            Some(Ordering::Equal)
        );
        assert_eq!(compare_versions("1.a", "1"), None);
    }

    #[test]
    fn block_from_any_extension_beats_redirect() {
        let mut registry = ExtensionRegistry::default();
        let redirect = r#"[{"id":1,"action":{"type":"redirect",
            "redirect":{"url":"https://r.example/"}},"condition":{"urlFilter":"ads"}}]"#;
        registry
            .install(blocker(), vec![("on".into(), rules(redirect))])
            .unwrap();
        let second = registry
            .install(blocker(), vec![("on".into(), rules(BLOCK_ADS))])
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("https://ads.example/")),
            Verdict::Block { by: second }
        );
    }

    #[test]
    fn upgrade_needs_no_host_access_but_redirect_does() {
        let mut registry = ExtensionRegistry::default();
        let upgrade = r#"[{"id":1,"action":{"type":"upgradeScheme"},"condition":{}}]"#;
        let id = registry
            .install(
                manifest(r#""declarativeNetRequest""#, ""),
                vec![("on".into(), rules(upgrade))],
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("http://a.example/")),
            Verdict::Redirect {
                to: Url::parse("https://a.example/").unwrap(),
                by: id
            }
        );

        let mut registry = ExtensionRegistry::default();
        let redirect = r#"[{"id":1,"action":{"type":"redirect",
            "redirect":{"url":"https://r.example/"}},"condition":{}}]"#;
        registry
            .install(
                manifest(r#""declarativeNetRequest""#, ""),
                vec![("on".into(), rules(redirect))],
            )
            .unwrap();
        assert_eq!(
            registry.evaluate(&request("http://a.example/")),
            Verdict::Allow
        );
    }
}
