/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Font visibility restriction against font fingerprinting.
//!
//! Pages can tell which fonts are installed by asking for a family by name and
//! measuring whether the text changes width. With `privacy_font_allowlist_enabled`
//! on, a family named in CSS (or in `@font-face` `local()`) is only matched
//! against system fonts when it is on `privacy_font_allowlist`; any other name
//! behaves as if the font were not installed. Web fonts, generic families such as
//! `serif`, and fallback fonts chosen for characters the page's fonts lack are not
//! affected, so text still renders.

use std::hash::{Hash, Hasher};

use parking_lot::Mutex;
use rustc_hash::{FxHashSet, FxHasher};
use servo_config::prefs;

/// The allowlist used when `privacy_font_allowlist` is empty: families common
/// across desktop and mobile systems, so allowing them reveals little beyond
/// the operating system, which the user agent string already does.
const DEFAULT_ALLOWLIST: &str = "Arial, Arial Black, Calibri, Cambria, Cantarell, \
    Comic Sans MS, Consolas, Courier, Courier New, DejaVu Sans, DejaVu Sans Mono, DejaVu Serif, \
    Georgia, Helvetica, Helvetica Neue, Impact, Liberation Mono, Liberation Sans, \
    Liberation Serif, Lucida Grande, Menlo, Monaco, Noto Color Emoji, Noto Sans, Noto Sans Mono, \
    Noto Serif, Roboto, Segoe UI, Segoe UI Emoji, Tahoma, Times, Times New Roman, Trebuchet MS, \
    Ubuntu, Verdana";

/// The parsed allowlist, and the signature of the preferences it came from.
static ALLOWLIST: Mutex<Option<(u64, FxHashSet<String>)>> = Mutex::new(None);

/// A value that changes whenever the font visibility preferences do. It is 0
/// when the restriction is off.
pub(crate) fn signature() -> u64 {
    let prefs = prefs::get();
    if !prefs.privacy_font_allowlist_enabled {
        return 0;
    }
    let mut hasher = FxHasher::default();
    prefs.privacy_font_allowlist.hash(&mut hasher);
    hasher.finish() | 1
}

fn parse(list: &str) -> FxHashSet<String> {
    list.split(',')
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether the system font family `name`, as named by a page, may be matched.
pub(crate) fn is_family_visible(name: &str) -> bool {
    let signature = signature();
    if signature == 0 {
        return true;
    }
    let mut allowlist = ALLOWLIST.lock();
    let families = match &mut *allowlist {
        Some((cached, families)) if *cached == signature => families,
        slot => {
            let prefs = prefs::get();
            let families = match prefs.privacy_font_allowlist.as_str() {
                "" => parse(DEFAULT_ALLOWLIST),
                list => parse(list),
            };
            &mut slot.insert((signature, families)).1
        },
    };
    families.contains(&name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_ALLOWLIST, parse};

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
}
