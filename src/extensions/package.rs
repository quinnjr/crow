/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An extension's files, unpacked and checked, ready to install.

use std::fmt;
use std::sync::atomic::AtomicUsize;

use rustc_hash::FxHashMap;

use crate::crx::{Crx, CrxError};
use crate::dnr::{self, Ruleset, RulesetError};
use crate::manifest::{Manifest, ManifestError};
use crate::zip::{ZipError, ZipFile, read_archive};

/// The most rulesets a manifest may list, as in Chrome.
const MAX_RULESETS: usize = 100;

#[derive(Debug)]
pub enum PackageError {
    /// The manifest lists more than 100 rulesets.
    TooManyRulesets(usize),
    /// Parsing a ruleset failed unexpectedly.
    RulesetFailed(String),
    Crx(CrxError),
    Zip(ZipError),
    MissingFile(String),
    NotUtf8(String),
    Manifest(ManifestError),
    Ruleset {
        id: String,
        error: RulesetError,
    },
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackageError::TooManyRulesets(count) => {
                write!(
                    f,
                    "the manifest lists {count} rulesets; at most {MAX_RULESETS} are allowed"
                )
            },
            PackageError::RulesetFailed(id) => write!(f, "ruleset {id} could not be parsed"),
            PackageError::Crx(error) => error.fmt(f),
            PackageError::Zip(error) => error.fmt(f),
            PackageError::MissingFile(path) => write!(f, "the package has no {path}"),
            PackageError::NotUtf8(path) => write!(f, "{path} is not UTF-8"),
            PackageError::Manifest(error) => error.fmt(f),
            PackageError::Ruleset { id, error } => write!(f, "ruleset {id}: {error}"),
        }
    }
}

impl std::error::Error for PackageError {}

/// An unpacked extension: its id, manifest, files, and enabled rulesets.
#[derive(Debug)]
pub struct ExtensionPackage {
    /// The Chrome extension id.
    pub id: String,
    /// Whether the Chrome Web Store's publisher key signed the package.
    pub signed_by_web_store: bool,
    pub manifest: Manifest,
    /// The rulesets the manifest enables, parsed and indexed.
    pub rulesets: Vec<(String, Ruleset)>,
    files: FxHashMap<String, Vec<u8>>,
}

/// Parses and indexes `(id, json)` rulesets, in order, on a few threads:
/// rulesets can be large. If a thread cannot be started, its share is parsed
/// on this one.
fn parse_rulesets(enabled: Vec<(String, &str)>) -> Result<Vec<(String, Ruleset)>, PackageError> {
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(enabled.len())
        .max(1);
    // Chrome's limit on `regexFilter` rules is per extension.
    let regex_budget = AtomicUsize::new(dnr::MAX_REGEX_RULES);
    let parse_share = |worker: usize| -> Vec<(usize, Result<Ruleset, RulesetError>)> {
        enabled
            .iter()
            .enumerate()
            .skip(worker)
            .step_by(workers)
            .map(|(index, (_, json))| {
                (index, Ruleset::parse_with_regex_budget(json, &regex_budget))
            })
            .collect()
    };
    let mut results: Vec<Option<Result<Ruleset, RulesetError>>> =
        (0..enabled.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                std::thread::Builder::new()
                    .name("ExtensionRulesets".into())
                    .spawn_scoped(scope, move || parse_share(worker))
                    .map_err(|_| worker)
            })
            .collect();
        for handle in handles {
            let share = match handle {
                Ok(handle) => handle.join().unwrap_or_default(),
                Err(worker) => parse_share(worker),
            };
            for (index, result) in share {
                results[index] = Some(result);
            }
        }
    });
    enabled
        .into_iter()
        .zip(results)
        .map(|((id, _), result)| match result {
            Some(Ok(ruleset)) => Ok((id, ruleset)),
            Some(Err(error)) => Err(PackageError::Ruleset { id, error }),
            // The thread parsing this ruleset panicked.
            None => Err(PackageError::RulesetFailed(id)),
        })
        .collect()
}

/// A manifest path relative to the extension's root: `/js/a.js` and
/// `js/a.js` name the same file.
fn normalize(path: &str) -> &str {
    path.trim_start_matches('/')
}

impl ExtensionPackage {
    /// Verifies and unpacks a CRX3 package, as the Chrome Web Store serves
    /// them. If `expected_id` is given, the package must be that extension.
    pub fn from_crx(bytes: &[u8], expected_id: Option<&str>) -> Result<Self, PackageError> {
        let crx = Crx::parse(bytes, expected_id).map_err(PackageError::Crx)?;
        let files = read_archive(crx.archive).map_err(PackageError::Zip)?;
        let mut package = Self::from_files(crx.id, files)?;
        package.signed_by_web_store = crx.signed_by_web_store;
        Ok(package)
    }

    /// An extension from its files. `id` is trusted as given.
    pub fn from_files(id: String, files: Vec<ZipFile>) -> Result<Self, PackageError> {
        let files: FxHashMap<String, Vec<u8>> = files
            .into_iter()
            .map(|file| (file.path, file.contents))
            .collect();
        let text = |path: &str| -> Result<&str, PackageError> {
            let bytes = files
                .get(normalize(path))
                .ok_or_else(|| PackageError::MissingFile(path.to_owned()))?;
            // Some editors write a byte order mark; JSON parsers reject it.
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            std::str::from_utf8(bytes).map_err(|_| PackageError::NotUtf8(path.to_owned()))
        };

        let manifest = Manifest::parse(text("manifest.json")?).map_err(PackageError::Manifest)?;

        if manifest.rule_resources.len() > MAX_RULESETS {
            return Err(PackageError::TooManyRulesets(manifest.rule_resources.len()));
        }
        let enabled: Vec<_> = manifest
            .rule_resources
            .iter()
            .filter(|resource| resource.enabled)
            .map(|resource| Ok((resource.id.clone(), text(&resource.path)?)))
            .collect::<Result<_, PackageError>>()?;
        let rulesets = parse_rulesets(enabled)?;

        Ok(ExtensionPackage {
            id,
            signed_by_web_store: false,
            manifest,
            rulesets,
            files,
        })
    }

    /// A file of the extension, by a path relative to its root.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(normalize(path)).map(Vec::as_slice)
    }

    /// The extension's name, with a `__MSG_key__` placeholder replaced by
    /// the message from the default locale.
    pub fn display_name(&self) -> String {
        let name = &self.manifest.name;
        let Some(key) = name
            .strip_prefix("__MSG_")
            .and_then(|rest| rest.strip_suffix("__"))
        else {
            return name.clone();
        };
        let locale = self.manifest.default_locale.as_deref().unwrap_or("en");
        self.file(&format!("_locales/{locale}/messages.json"))
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
            .and_then(|messages| {
                messages.as_object()?.iter().find_map(|(candidate, value)| {
                    candidate
                        .eq_ignore_ascii_case(key)
                        .then(|| value.get("message")?.as_str().map(str::to_owned))?
                })
            })
            .unwrap_or_else(|| name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crx::CrxError;
    use crate::zip::tests::build_archive;

    const MANIFEST: &str = r#"{
        "manifest_version": 3,
        "name": "__MSG_extName__",
        "default_locale": "en",
        "version": "1.0",
        "permissions": ["declarativeNetRequest"],
        "declarative_net_request": { "rule_resources": [
            { "id": "main", "enabled": true, "path": "/rules/main.json" },
            { "id": "extra", "enabled": false, "path": "/rules/missing.json" }
        ]}
    }"#;
    const RULES: &str =
        r#"[{"id":1,"action":{"type":"block"},"condition":{"urlFilter":"||ads.example^"}}]"#;
    const MESSAGES: &str = r#"{"extname":{"message":"Test Blocker"}}"#;

    fn files(entries: &[(&str, &str)]) -> Vec<ZipFile> {
        let archive = build_archive(
            &entries
                .iter()
                .map(|(path, text)| (*path, text.as_bytes()))
                .collect::<Vec<_>>(),
            true,
        );
        read_archive(&archive).unwrap()
    }

    #[test]
    fn loads_enabled_rulesets_and_localized_name() {
        let package = ExtensionPackage::from_files(
            "a".repeat(32),
            files(&[
                ("manifest.json", MANIFEST),
                ("rules/main.json", RULES),
                ("_locales/en/messages.json", MESSAGES),
            ]),
        )
        .unwrap();
        assert_eq!(package.rulesets.len(), 1);
        assert_eq!(package.rulesets[0].0, "main");
        assert_eq!(package.rulesets[0].1.rules.len(), 1);
        assert_eq!(package.display_name(), "Test Blocker");
        assert!(package.file("/rules/main.json").is_some());
    }

    /// A CRX3 package signed with a throwaway 2048-bit RSA key, built with
    /// `openssl dgst -sha256 -sign`. It holds `MANIFEST`-like files.
    const FIXTURE: &[u8] = include_bytes!("tests/fixture.crx");
    const FIXTURE_ID: &str = "aocoemojbdbahfipaofijnkkicogcjia";

    #[test]
    fn verifies_and_unpacks_a_signed_crx() {
        let package = ExtensionPackage::from_crx(FIXTURE, Some(FIXTURE_ID)).unwrap();
        assert_eq!(package.id, FIXTURE_ID);
        assert!(!package.signed_by_web_store);
        assert_eq!(package.display_name(), "Fixture Blocker");
        assert_eq!(package.manifest.version, "1.2.3");
        assert_eq!(package.rulesets[0].1.rules.len(), 1);
    }

    #[test]
    fn verifies_an_ecdsa_signed_crx() {
        // Signed with a throwaway P-256 key, the same way.
        let fixture = include_bytes!("tests/fixture-ecdsa.crx");
        let package =
            ExtensionPackage::from_crx(fixture, Some("picilhbdfbckahnljjglhlkencnmagoc")).unwrap();
        assert_eq!(package.display_name(), "Fixture Blocker");
        let mut tampered = fixture.to_vec();
        let last = tampered.len() - 30;
        tampered[last] ^= 1;
        assert!(matches!(
            ExtensionPackage::from_crx(&tampered, None),
            Err(PackageError::Crx(CrxError::BadSignature))
        ));
    }

    #[test]
    fn rejects_a_tampered_or_mismatched_crx() {
        let mut tampered = FIXTURE.to_vec();
        let last = tampered.len() - 30;
        tampered[last] ^= 1;
        assert!(matches!(
            ExtensionPackage::from_crx(&tampered, None),
            Err(PackageError::Crx(CrxError::BadSignature))
        ));
        assert!(matches!(
            ExtensionPackage::from_crx(FIXTURE, Some(&"a".repeat(32))),
            Err(PackageError::Crx(CrxError::WrongId { .. }))
        ));
    }

    /// Loads a real package, such as one downloaded from the Chrome Web
    /// Store, named by `CROW_TEST_CRX`.
    #[test]
    #[ignore = "needs CROW_TEST_CRX"]
    fn loads_a_real_crx() {
        let path = std::env::var("CROW_TEST_CRX").expect("CROW_TEST_CRX names a .crx file");
        let bytes = std::fs::read(path).unwrap();
        let start = std::time::Instant::now();
        let package = ExtensionPackage::from_crx(&bytes, None).unwrap();
        assert!(package.signed_by_web_store);
        let rules: usize = package.rulesets.iter().map(|(_, r)| r.rules.len()).sum();
        let skipped: usize = package
            .rulesets
            .iter()
            .map(|(_, r)| r.skipped_count())
            .sum();
        println!(
            "{} {} ({}): {} rulesets, {rules} rules, {skipped} skipped, in {:?}",
            package.display_name(),
            package.manifest.version,
            package.id,
            package.rulesets.len(),
            start.elapsed()
        );
    }

    #[test]
    fn reports_missing_files() {
        let error =
            ExtensionPackage::from_files("a".repeat(32), files(&[("manifest.json", MANIFEST)]))
                .unwrap_err();
        assert!(matches!(error, PackageError::MissingFile(path) if path == "/rules/main.json"));
        let error = ExtensionPackage::from_files("a".repeat(32), Vec::new()).unwrap_err();
        assert!(matches!(error, PackageError::MissingFile(path) if path == "manifest.json"));
    }
}
