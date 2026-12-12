/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Font visibility restriction against font fingerprinting.
//!
//! Pages can tell which fonts are installed by asking for a family by name and
//! measuring whether the text changes width. With `privacy_font_allowlist_enabled`
//! on, a family named in CSS is only matched against system fonts when it is
//! on `privacy_font_allowlist`, and a face named in `@font-face` `local()` only
//! when its family is; any other name behaves as if the font were not
//! installed. Web fonts, generic families such as
//! `serif`, and fallback fonts chosen for characters the page's fonts lack are not
//! affected, so text still renders.

use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::{Mutex, RwLock};
use rustc_hash::FxHashSet;

use crate::config::prefs::{self, PrefValue, Preferences, PreferencesObserver};

/// The allowlist used when `privacy_font_allowlist` names no family: families
/// that operating systems or common Linux font packages ship, so allowing them
/// reveals little beyond the operating system, which the user agent string
/// already does. Fonts that come with other software, such as Microsoft
/// Office's Calibri, or with one Linux distribution, such as Ubuntu, are left
/// out.
const DEFAULT_ALLOWLIST: &str = "Arial, Arial Black, Comic Sans MS, Courier, Courier New, \
    DejaVu Sans, DejaVu Sans Mono, DejaVu Serif, Georgia, Helvetica, Helvetica Neue, Impact, \
    Liberation Mono, Liberation Sans, Liberation Serif, Lucida Grande, Menlo, Monaco, \
    Noto Color Emoji, Noto Sans, Noto Sans Mono, Noto Serif, Roboto, Segoe UI, Segoe UI Emoji, \
    Tahoma, Times, Times New Roman, Trebuchet MS, Verdana";

/// The current [`signature`], kept up to date by [`VisibilityObserver`] so that
/// the layout hot path reads an atomic rather than the preferences.
static SIGNATURE: AtomicU64 = AtomicU64::new(0);
/// Set when the preferences change and [`SIGNATURE`] must be recomputed.
static SIGNATURE_STALE: AtomicBool = AtomicBool::new(true);
/// Serializes recomputing [`SIGNATURE`], so an older result never overwrites a
/// newer one.
static SIGNATURE_LOCK: Mutex<()> = Mutex::new(());
static REGISTER_OBSERVER: Once = Once::new();

/// The parsed allowlist, and the signature of the preferences it came from.
/// Layout threads only read it, so they do not contend unless it changes.
static ALLOWLIST: RwLock<Option<(u64, FxHashSet<String>)>> = RwLock::new(None);

struct VisibilityObserver;

impl PreferencesObserver for VisibilityObserver {
    fn prefs_changed(&self, changes: &[(&'static str, PrefValue)]) {
        if changes.iter().any(|(name, _)| {
            matches!(
                *name,
                "privacy_font_allowlist_enabled" | "privacy_font_allowlist"
            )
        }) {
            SIGNATURE_STALE.store(true, Ordering::Release);
        }
    }
}

/// The last signature given out while the restriction was on.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// A new signature for `prefs`: 0 when the restriction is off, and otherwise
/// one never given out before, as the preferences may have changed. A count,
/// not a hash of the list, so that two lists can never share one.
fn signature_of(prefs: &Preferences) -> u64 {
    if !prefs.privacy_font_allowlist_enabled {
        return 0;
    }
    GENERATION.fetch_add(1, Ordering::AcqRel) + 1
}

/// A value that changes whenever the font visibility preferences do. It is 0
/// when the restriction is off.
pub(crate) fn signature() -> u64 {
    REGISTER_OBSERVER.call_once(|| prefs::add_observer(Box::new(VisibilityObserver)));
    if SIGNATURE_STALE.load(Ordering::Acquire) {
        let _guard = SIGNATURE_LOCK.lock();
        // The observer runs after the preferences are written, so clearing the
        // flag before reading them never loses a change.
        if SIGNATURE_STALE.swap(false, Ordering::AcqRel) {
            SIGNATURE.store(signature_of(&prefs::get()), Ordering::Release);
        }
    }
    SIGNATURE.load(Ordering::Acquire)
}

fn parse(list: &str) -> FxHashSet<String> {
    list.split(',')
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The families on the allowlist in `prefs`, or on the default list when it
/// names none.
fn allowed_families(prefs: &Preferences) -> FxHashSet<String> {
    let families = parse(&prefs.privacy_font_allowlist);
    if families.is_empty() {
        parse(DEFAULT_ALLOWLIST)
    } else {
        families
    }
}

/// Whether the system font family `name`, as named by a page, may be matched.
pub(crate) fn is_family_visible(name: &str) -> bool {
    let signature = signature();
    if signature == 0 {
        return true;
    }
    // Families are mostly named in lowercase ASCII already, so look the name up
    // as it is first, and lowercase it only when that fails.
    let contains = |families: &FxHashSet<String>| {
        families.contains(name) ||
            (name.chars().any(char::is_uppercase) && families.contains(&name.to_lowercase()))
    };
    {
        let allowlist = ALLOWLIST.read();
        if let Some((cached, families)) = &*allowlist &&
            *cached == signature
        {
            return contains(families);
        }
    }
    let mut allowlist = ALLOWLIST.write();
    if !matches!(&*allowlist, Some((cached, _)) if *cached == signature) {
        // The preferences are read after `signature`, so the list is never
        // older than it; if they changed in between, the observer has marked
        // the signature stale, and the next call parses the list again.
        *allowlist = Some((signature, allowed_families(&prefs::get())));
    }
    allowlist
        .as_ref()
        .is_some_and(|(_, families)| contains(families))
}

#[cfg(test)]
mod tests {
    use super::{
        ALLOWLIST, DEFAULT_ALLOWLIST, allowed_families, is_family_visible, parse, signature,
    };
    use crate::config::prefs::{self, Preferences};

    #[test]
    fn the_parsed_allowlist_is_reused_until_the_preferences_change() {
        // Preferences are global: put them back however the test ends, so
        // that tests run after it in this process still see system fonts.
        struct RestorePreferences(Preferences);
        impl Drop for RestorePreferences {
            fn drop(&mut self) {
                prefs::set(self.0.clone());
            }
        }
        let _restore = RestorePreferences(prefs::get().clone());
        let mut preferences = prefs::get().clone();
        preferences.privacy_font_allowlist_enabled = true;
        preferences.privacy_font_allowlist = "Arial".into();
        prefs::set(preferences.clone());

        assert!(is_family_visible("Arial"));
        assert!(!is_family_visible("Comic Sans MS"));
        let first = signature();
        assert_ne!(first, 0);
        assert!(matches!(&*ALLOWLIST.read(), Some((cached, _)) if *cached == first));
        // Looking up again neither changes the signature nor parses again.
        assert!(is_family_visible("arial"));
        assert_eq!(signature(), first);
        assert!(matches!(&*ALLOWLIST.read(), Some((cached, _)) if *cached == first));

        preferences.privacy_font_allowlist = "Comic Sans MS".into();
        prefs::set(preferences);
        assert!(!is_family_visible("Arial"));
        assert!(is_family_visible("Comic Sans MS"));
        assert_ne!(signature(), first);
    }

    #[test]
    fn parse_trims_lowercases_and_skips_empty_entries() {
        let families = parse(" Arial, DejaVu Sans ,,times new ROMAN,");
        assert_eq!(families.len(), 3);
        assert!(families.contains("arial"));
        assert!(families.contains("dejavu sans"));
        assert!(families.contains("times new roman"));
    }

    #[test]
    fn default_allowlist_parses_to_distinct_families() {
        let families = parse(DEFAULT_ALLOWLIST);
        assert_eq!(families.len(), DEFAULT_ALLOWLIST.split(',').count());
        assert!(families.contains("dejavu sans"));
        assert!(families.contains("times new roman"));
    }

    #[test]
    fn an_allowlist_naming_no_family_means_the_default() {
        let mut prefs = Preferences::default();
        for list in ["", " ", ",", " , ,"] {
            prefs.privacy_font_allowlist = list.into();
            assert_eq!(
                allowed_families(&prefs),
                parse(DEFAULT_ALLOWLIST),
                "{list:?}"
            );
        }
        prefs.privacy_font_allowlist = "Arial".into();
        assert_eq!(allowed_families(&prefs).len(), 1);
    }
}
