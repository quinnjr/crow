/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `manifest.json`, Manifest V3 with Satellite's additions.
//!
//! <https://developer.chrome.com/docs/extensions/reference/manifest>

use std::fmt;

use serde::Deserialize;

use crate::match_pattern::{InvalidMatchPattern, MatchPattern};

/// A permission from the manifest's `permissions` list that Satellite acts on.
/// Others are kept as [`Permission::Other`] and do nothing yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Permission {
    DeclarativeNetRequest,
    DeclarativeNetRequestWithHostAccess,
    WebRequest,
    /// Lets a `webRequest` listener cancel or redirect a request. Chrome
    /// refuses it in Manifest V3 for extensions not installed by policy;
    /// Satellite honours it, so content blockers keep working.
    WebRequestBlocking,
    Other(String),
}

impl From<String> for Permission {
    fn from(name: String) -> Permission {
        match name.as_str() {
            "declarativeNetRequest" => Permission::DeclarativeNetRequest,
            "declarativeNetRequestWithHostAccess" => {
                Permission::DeclarativeNetRequestWithHostAccess
            },
            "webRequest" => Permission::WebRequest,
            "webRequestBlocking" => Permission::WebRequestBlocking,
            _ => Permission::Other(name),
        }
    }
}

/// One entry of `declarative_net_request.rule_resources`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct RuleResource {
    pub id: String,
    pub enabled: bool,
    /// The rules file, relative to the extension's root.
    pub path: String,
}

/// The extension's background service worker.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Background {
    pub service_worker: String,
}

/// When a content script runs.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RunAt {
    DocumentStart,
    DocumentEnd,
    #[default]
    DocumentIdle,
}

/// The JavaScript world a content script runs in.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "UPPERCASE")]
pub enum World {
    /// A separate realm that shares the page's DOM but not its globals.
    #[default]
    Isolated,
    /// The page's own realm. uBlock Origin injects its scriptlets here.
    Main,
}

/// One entry of `content_scripts`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct ContentScript {
    pub matches: Vec<String>,
    #[serde(default)]
    pub js: Vec<String>,
    #[serde(default)]
    pub css: Vec<String>,
    #[serde(default)]
    pub run_at: RunAt,
    #[serde(default)]
    pub all_frames: bool,
    #[serde(default)]
    pub world: World,
}

#[derive(Deserialize)]
struct RawManifest {
    manifest_version: u32,
    name: String,
    default_locale: Option<String>,
    version: String,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    host_permissions: Vec<String>,
    background: Option<Background>,
    #[serde(default)]
    content_scripts: Vec<ContentScript>,
    declarative_net_request: Option<RawDeclarativeNetRequest>,
}

#[derive(Deserialize)]
struct RawDeclarativeNetRequest {
    #[serde(default)]
    rule_resources: Vec<RuleResource>,
}

/// A parsed, validated manifest.
#[derive(Clone, Debug)]
pub struct Manifest {
    /// The name, which may be a `__MSG_name__` placeholder. See
    /// [`crate::package::ExtensionPackage::display_name`].
    pub name: String,
    pub default_locale: Option<String>,
    pub version: String,
    pub permissions: Vec<Permission>,
    pub host_permissions: Vec<MatchPattern>,
    pub background: Option<Background>,
    pub content_scripts: Vec<ContentScript>,
    pub rule_resources: Vec<RuleResource>,
}

#[derive(Debug)]
pub enum ManifestError {
    Json(serde_json::Error),
    /// Satellite loads Manifest V3 only.
    UnsupportedVersion(u32),
    HostPermission(InvalidMatchPattern),
    /// `declarative_net_request` without either DNR permission.
    RulesWithoutPermission,
    /// `webRequestBlocking` without `webRequest`.
    BlockingWithoutWebRequest,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::Json(error) => write!(f, "manifest is not valid JSON: {error}"),
            ManifestError::UnsupportedVersion(version) => {
                write!(f, "manifest_version {version} is not supported; use 3")
            },
            ManifestError::HostPermission(error) => write!(f, "host_permissions: {error}"),
            ManifestError::RulesWithoutPermission => {
                f.write_str("declarative_net_request needs the declarativeNetRequest permission")
            },
            ManifestError::BlockingWithoutWebRequest => {
                f.write_str("webRequestBlocking needs the webRequest permission")
            },
        }
    }
}

impl std::error::Error for ManifestError {}

impl Manifest {
    /// Parses and validates `manifest.json`.
    pub fn parse(json: &str) -> Result<Manifest, ManifestError> {
        let raw: RawManifest = serde_json::from_str(json).map_err(ManifestError::Json)?;
        if raw.manifest_version != 3 {
            return Err(ManifestError::UnsupportedVersion(raw.manifest_version));
        }
        let host_permissions = raw
            .host_permissions
            .iter()
            .map(|pattern| MatchPattern::parse(pattern))
            .collect::<Result<_, _>>()
            .map_err(ManifestError::HostPermission)?;
        let manifest = Manifest {
            name: raw.name,
            default_locale: raw.default_locale,
            version: raw.version,
            permissions: raw.permissions.into_iter().map(Permission::from).collect(),
            host_permissions,
            background: raw.background,
            content_scripts: raw.content_scripts,
            rule_resources: raw
                .declarative_net_request
                .map(|dnr| dnr.rule_resources)
                .unwrap_or_default(),
        };
        if !manifest.rule_resources.is_empty() && !manifest.has_dnr_permission() {
            return Err(ManifestError::RulesWithoutPermission);
        }
        if manifest.has(&Permission::WebRequestBlocking) && !manifest.has(&Permission::WebRequest) {
            return Err(ManifestError::BlockingWithoutWebRequest);
        }
        Ok(manifest)
    }

    pub fn has(&self, permission: &Permission) -> bool {
        self.permissions.contains(permission)
    }

    pub fn has_dnr_permission(&self) -> bool {
        self.has(&Permission::DeclarativeNetRequest) ||
            self.has(&Permission::DeclarativeNetRequestWithHostAccess)
    }

    /// Whether the extension has host access to `url`. As in Chrome, only
    /// the scheme and host of each host permission count.
    pub fn has_host_access(&self, url: &url::Url) -> bool {
        self.host_permissions
            .iter()
            .any(|pattern| pattern.matches_scheme_and_host(url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape of uBlock Origin's manifest, cut down, with the permissions
    /// it needs for blocking `webRequest` on Manifest V3.
    const UBLOCK_LIKE: &str = r#"{
        "manifest_version": 3,
        "name": "uBlock Origin",
        "version": "1.60.0",
        "permissions": ["declarativeNetRequest", "webRequest", "webRequestBlocking",
                        "storage", "scripting"],
        "host_permissions": ["<all_urls>"],
        "background": { "service_worker": "js/background.js" },
        "content_scripts": [{
            "matches": ["http://*/*", "https://*/*"],
            "js": ["js/contentscript.js"],
            "run_at": "document_start",
            "all_frames": true
        }, {
            "matches": ["https://*/*"],
            "js": ["js/scriptlets.js"],
            "run_at": "document_start",
            "world": "MAIN"
        }],
        "declarative_net_request": {
            "rule_resources": [{ "id": "default", "enabled": true, "path": "rules.json" }]
        }
    }"#;

    #[test]
    fn parses_content_blocker_manifest() {
        let manifest = Manifest::parse(UBLOCK_LIKE).unwrap();
        assert!(manifest.has(&Permission::WebRequestBlocking));
        assert!(manifest.has(&Permission::Other("storage".into())));
        assert_eq!(manifest.rule_resources[0].path, "rules.json");
        assert_eq!(manifest.content_scripts[0].run_at, RunAt::DocumentStart);
        assert_eq!(manifest.content_scripts[0].world, World::Isolated);
        assert_eq!(manifest.content_scripts[1].world, World::Main);
        assert!(manifest.has_host_access(&url::Url::parse("https://a.example/").unwrap()));
    }

    #[test]
    fn rejects_manifest_v2() {
        let error =
            Manifest::parse(r#"{"manifest_version":2,"name":"x","version":"1"}"#).unwrap_err();
        assert!(matches!(error, ManifestError::UnsupportedVersion(2)));
    }

    #[test]
    fn rejects_rules_without_permission() {
        let json = r#"{"manifest_version":3,"name":"x","version":"1",
            "declarative_net_request":{"rule_resources":[
                {"id":"r","enabled":true,"path":"r.json"}]}}"#;
        assert!(matches!(
            Manifest::parse(json),
            Err(ManifestError::RulesWithoutPermission)
        ));
    }

    #[test]
    fn rejects_blocking_without_web_request() {
        let json = r#"{"manifest_version":3,"name":"x","version":"1",
            "permissions":["webRequestBlocking"]}"#;
        assert!(matches!(
            Manifest::parse(json),
            Err(ManifestError::BlockingWithoutWebRequest)
        ));
    }

    #[test]
    fn rejects_bad_host_permission() {
        let json = r#"{"manifest_version":3,"name":"x","version":"1",
            "host_permissions":["not a pattern"]}"#;
        assert!(matches!(
            Manifest::parse(json),
            Err(ManifestError::HostPermission(_))
        ));
    }
}
