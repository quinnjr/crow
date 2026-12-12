/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An extension's files, unpacked and checked, ready to install.

use std::fmt;
use std::sync::{Mutex, PoisonError};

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
/// rulesets can be large.
///
/// Chrome's limit of 1,000 `regexFilter` rules is per extension. So that the
/// rules it keeps do not depend on which thread finishes first, rulesets are
/// read first, then each is given a share of the limit in manifest order,
/// then their `regexFilter` rules are compiled and the rulesets indexed.
fn parse_rulesets(enabled: Vec<(String, &str)>) -> Result<Vec<(String, Ruleset)>, PackageError> {
    let (ids, jsons): (Vec<String>, Vec<&str>) = enabled.into_iter().unzip();
    let mut read = Vec::with_capacity(ids.len());
    for (id, result) in ids.iter().zip(in_parallel(jsons, Ruleset::read)) {
        match result {
            Some(Ok(parsed)) => read.push(parsed),
            Some(Err(error)) => {
                return Err(PackageError::Ruleset {
                    id: id.clone(),
                    error,
                });
            },
            // The thread reading this ruleset panicked.
            None => return Err(PackageError::RulesetFailed(id.clone())),
        }
    }
    let mut regex_budget = dnr::MAX_REGEX_RULES;
    let shares: Vec<_> = read
        .into_iter()
        .map(|parsed| {
            let share = parsed.regex_rule_count().min(regex_budget);
            regex_budget -= share;
            (parsed, share)
        })
        .collect();
    ids.into_iter()
        .zip(in_parallel(shares, |(parsed, share)| parsed.compile(share)))
        .map(|(id, ruleset)| match ruleset {
            Some(ruleset) => Ok((id, ruleset)),
            None => Err(PackageError::RulesetFailed(id)),
        })
        .collect()
}

/// A thread's share of [`in_parallel`]'s items, with their positions, until
/// the thread takes it.
type Slot<T> = Mutex<Option<Vec<(usize, T)>>>;

/// Runs `work` on each of `items` on a few threads, keeping their order.
/// An item's result is `None` if its thread panicked. If a thread cannot be
/// started, its share runs on this one.
fn in_parallel<T: Send, R: Send>(items: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<Option<R>> {
    let count = items.len();
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(count)
        .max(1);
    let mut shares: Vec<Vec<(usize, T)>> = (0..workers).map(|_| Vec::new()).collect();
    for (index, item) in items.into_iter().enumerate() {
        shares[index % workers].push((index, item));
    }
    let work = &work;
    let run = move |share: Vec<(usize, T)>| -> Vec<(usize, R)> {
        share
            .into_iter()
            .map(|(index, item)| (index, work(item)))
            .collect()
    };
    // `spawn_scoped` consumes its closure even when the thread cannot start,
    // so each share waits in a slot that a failed start can take it back from.
    let slots: Vec<Slot<T>> = shares
        .into_iter()
        .map(|share| Mutex::new(Some(share)))
        .collect();
    let take = |slot: &Slot<T>| {
        slot.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_default()
    };
    let mut results: Vec<Option<R>> = (0..count).map(|_| None).collect();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        let mut inline = Vec::new();
        for slot in &slots {
            match std::thread::Builder::new()
                .name("ExtensionRulesets".into())
                .spawn_scoped(scope, move || run(take(slot)))
            {
                Ok(handle) => handles.push(handle),
                Err(_) => inline.push(take(slot)),
            }
        }
        for handle in handles {
            for (index, result) in handle.join().unwrap_or_default() {
                results[index] = Some(result);
            }
        }
        for share in inline {
            for (index, result) in run(share) {
                results[index] = Some(result);
            }
        }
    });
    results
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
    /// Store, named by `SATELLITE_TEST_CRX`.
    #[test]
    #[ignore = "needs SATELLITE_TEST_CRX"]
    fn loads_a_real_crx() {
        let path =
            std::env::var("SATELLITE_TEST_CRX").expect("SATELLITE_TEST_CRX names a .crx file");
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
