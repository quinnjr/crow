/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ffi::{CStr, CString};
use std::ptr;

use fontconfig_sys::constants::{
    FC_FAMILY, FC_FILE, FC_FONTFORMAT, FC_FULLNAME, FC_INDEX, FC_POSTSCRIPT_NAME, FC_SLANT,
    FC_SLANT_ITALIC, FC_SLANT_OBLIQUE, FC_WEIGHT, FC_WEIGHT_BOLD, FC_WEIGHT_EXTRABLACK,
    FC_WEIGHT_REGULAR, FC_WIDTH, FC_WIDTH_CONDENSED, FC_WIDTH_EXPANDED, FC_WIDTH_EXTRACONDENSED,
    FC_WIDTH_EXTRAEXPANDED, FC_WIDTH_NORMAL, FC_WIDTH_SEMICONDENSED, FC_WIDTH_SEMIEXPANDED,
    FC_WIDTH_ULTRACONDENSED, FC_WIDTH_ULTRAEXPANDED,
};
use fontconfig_sys::{
    FcChar8, FcConfigGetCurrent, FcConfigGetFonts, FcConfigSubstitute, FcDefaultSubstitute,
    FcFontMatch, FcFontSet, FcFontSetDestroy, FcFontSetList, FcMatchPattern, FcNameParse,
    FcObjectSetAdd, FcObjectSetCreate, FcObjectSetDestroy, FcPattern, FcPatternAddString,
    FcPatternCreate, FcPatternDestroy, FcPatternGetInteger, FcPatternGetString, FcResultMatch,
    FcSetSystem,
};
use icu_locale_core::subtags::language;
use libc::{c_char, c_int};
use log::debug;
use style::Atom;
use style::values::computed::font::GenericFontFamily;
use style::values::computed::{FontStyle, FontWeight, FontWidth};
use unicode_script::Script;

use crate::base::text::{UnicodeBlock, UnicodeBlockMethod};
use crate::fonts::font::map_platform_values_to_style_values;
use crate::fonts::platform::add_noto_fallback_families;
use crate::fonts::{
    EmojiPresentationPreference, FallbackFontSelectionOptions, FontIdentifier,
    LowercaseFontFamilyName,
};
use crate::fonts_traits::{FontTemplate, FontTemplateDescriptor, LocalFontIdentifier};

pub(crate) fn for_each_available_family<F>(mut callback: F)
where
    F: FnMut(&str),
{
    unsafe {
        let config = FcConfigGetCurrent();
        let font_set = FcConfigGetFonts(config, FcSetSystem);
        for i in 0..((*font_set).nfont as isize) {
            let font = (*font_set).fonts.offset(i);
            let mut family: *mut FcChar8 = ptr::null_mut();
            let mut format: *mut FcChar8 = ptr::null_mut();
            let mut v: c_int = 0;
            if FcPatternGetString(*font, FC_FONTFORMAT.as_ptr() as *mut c_char, v, &mut format) !=
                FcResultMatch
            {
                continue;
            }

            // Skip bitmap fonts. They aren't supported by FreeType.
            let fontformat = CStr::from_ptr(format as *const c_char);
            if !matches!(fontformat.to_bytes(), b"TrueType" | b"CFF" | b"Type 1") {
                continue;
            }

            while FcPatternGetString(*font, FC_FAMILY.as_ptr() as *mut c_char, v, &mut family) ==
                FcResultMatch
            {
                let family_name = match CStr::from_ptr(family as *const c_char).to_str() {
                    Ok(family_name) => family_name,
                    Err(error) => {
                        log::error!(
                            "Ignoring font family because its name contains invalid UTF-8: {error:?}"
                        );
                        // Move on to the next name, or this one is read forever.
                        v += 1;
                        continue;
                    },
                };
                callback(family_name);
                v += 1;
            }
        }
    }
}

pub(crate) fn for_each_variation<F>(family_name: &str, mut callback: F)
where
    F: FnMut(FontTemplate),
{
    unsafe {
        let config = FcConfigGetCurrent();
        let mut font_set = FcConfigGetFonts(config, FcSetSystem);
        let font_set_array_ptr = &mut font_set;
        let pattern = FcPatternCreate();
        debug_assert!(!pattern.is_null());
        if pattern.is_null() {
            log::error!("Failed to create FcPattern");
            return;
        }

        let Ok(family_name_cstr) = CString::new(family_name) else {
            return;
        };
        let ok = FcPatternAddString(
            pattern,
            FC_FAMILY.as_ptr() as *mut c_char,
            family_name_cstr.as_ptr() as *const FcChar8,
        );
        debug_assert_ne!(ok, 0);
        if ok == 0 {
            log::error!("Failed to create FcPattern");
            return;
        }

        let object_set = FcObjectSetCreate();
        debug_assert!(!object_set.is_null());
        if object_set.is_null() {
            log::error!("Failed to create FcObjectSet");
            return;
        }

        FcObjectSetAdd(object_set, FC_FILE.as_ptr() as *mut c_char);
        FcObjectSetAdd(object_set, FC_INDEX.as_ptr() as *mut c_char);
        FcObjectSetAdd(object_set, FC_WEIGHT.as_ptr() as *mut c_char);
        FcObjectSetAdd(object_set, FC_SLANT.as_ptr() as *mut c_char);
        FcObjectSetAdd(object_set, FC_WIDTH.as_ptr() as *mut c_char);

        let matches = FcFontSetList(config, font_set_array_ptr, 1, pattern, object_set);
        debug!("Found {} variations for {}", (*matches).nfont, family_name);

        for variation_index in 0..((*matches).nfont as isize) {
            let font = (*matches).fonts.offset(variation_index);
            if let Some(template) = template_from_pattern(*font) {
                callback(template);
            }
        }

        FcFontSetDestroy(matches);
        FcPatternDestroy(pattern);
        FcObjectSetDestroy(object_set);
    }
}

/// The template for the face that a fontconfig pattern listed with `FC_FILE`,
/// `FC_INDEX`, `FC_WEIGHT`, `FC_SLANT`, and `FC_WIDTH` describes.
///
/// # Safety
///
/// `font` must be a valid pattern.
unsafe fn template_from_pattern(font: *mut FcPattern) -> Option<FontTemplate> {
    unsafe {
        let mut path: *mut FcChar8 = ptr::null_mut();
        if FcPatternGetString(font, FC_FILE.as_ptr() as *mut c_char, 0, &mut path) != FcResultMatch
        {
            return None;
        }

        let mut index: libc::c_int = 0;
        if FcPatternGetInteger(font, FC_INDEX.as_ptr() as *mut c_char, 0, &mut index) !=
            FcResultMatch
        {
            return None;
        }

        let weight = font_weight_from_fontconfig_pattern(font)?;
        let width = font_width_from_fontconfig_pattern(font)?;
        let style = font_style_from_fontconfig_pattern(font)?;

        let path = match CStr::from_ptr(path as *const c_char).to_str() {
            Ok(path) => path,
            Err(error) => {
                log::error!(
                    "Ignoring font face because its file path contains invalid UTF-8: {error:?}"
                );
                return None;
            },
        };
        let local_font_identifier = LocalFontIdentifier {
            path: Atom::from(path),
            face_index: (index & 0xFFFF) as u16,
            named_instance_index: (index >> 16) as u16,
        };
        let descriptor = FontTemplateDescriptor::new(weight, width, style);

        Some(FontTemplate::new(
            FontIdentifier::Local(local_font_identifier),
            descriptor,
            None,
        ))
    }
}

/// The installed faces, as `for_each_local_font_face` walks them: a copy of the
/// current fontconfig configuration's font list, which the copy owns, so that
/// another thread can walk it while fontconfig replaces the configuration.
pub(crate) struct LocalFontFaces(*mut FcFontSet);

// SAFETY: The font set is a copy that nothing else refers to, and only its
// owner reads or frees it.
unsafe impl Send for LocalFontFaces {}

impl Drop for LocalFontFaces {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { FcFontSetDestroy(self.0) };
        }
    }
}

/// Take the installed faces from the current fontconfig configuration's system
/// fonts, which family matching walks too, so that both see the same fonts.
/// Call this on the font service thread, which walks them for family
/// matching, rather than alongside it.
pub(crate) fn local_font_faces() -> LocalFontFaces {
    unsafe {
        let pattern = FcPatternCreate();
        let object_set = FcObjectSetCreate();
        for object in [
            FC_FILE,
            FC_INDEX,
            FC_WEIGHT,
            FC_WIDTH,
            FC_SLANT,
            FC_FONTFORMAT,
            FC_FAMILY,
            FC_FULLNAME,
            FC_POSTSCRIPT_NAME,
        ] {
            FcObjectSetAdd(object_set, object.as_ptr() as *mut c_char);
        }
        // The system fonts only, which family matching walks too, not the
        // application fonts. Passing the configuration keeps fontconfig from
        // bringing it up to date first, which could replace it.
        let config = FcConfigGetCurrent();
        let mut system_fonts = FcConfigGetFonts(config, FcSetSystem);
        let font_set = if system_fonts.is_null() {
            ptr::null_mut()
        } else {
            FcFontSetList(config, &mut system_fonts, 1, pattern, object_set)
        };
        FcObjectSetDestroy(object_set);
        FcPatternDestroy(pattern);
        LocalFontFaces(font_set)
    }
}

/// Calls `callback` with the full font names and PostScript names of each
/// face of `faces`, its template, and the names of its family, for matching
/// `@font-face` `local()` sources. <https://drafts.csswg.org/css-fonts/#src-desc>
pub(crate) fn for_each_local_font_face<F>(faces: LocalFontFaces, mut callback: F)
where
    F: FnMut(Vec<String>, FontTemplate, Vec<String>),
{
    let font_set = faces.0;
    if font_set.is_null() {
        return;
    }
    unsafe {
        for index in 0..((*font_set).nfont as isize) {
            let font = *(*font_set).fonts.offset(index);
            // FreeType cannot load bitmap fonts.
            if !pattern_has_string(font, FC_FONTFORMAT, |format| {
                matches!(format, b"TrueType" | b"CFF" | b"Type 1")
            }) {
                continue;
            }
            let mut names = pattern_strings(font, FC_FULLNAME);
            names.extend(pattern_strings(font, FC_POSTSCRIPT_NAME));
            // Every family name, as family matching accepts any of them:
            // fontconfig lists one per language a font names its family in.
            let family_names = pattern_strings(font, FC_FAMILY);
            if names.is_empty() || family_names.is_empty() {
                continue;
            }
            if let Some(template) = template_from_pattern(font) {
                callback(names, template, family_names);
            }
        }
    }
}

/// The values of the string `object` of `font` that are valid UTF-8.
///
/// # Safety
///
/// `font` must be a valid pattern.
unsafe fn pattern_strings(font: *mut FcPattern, object: &CStr) -> Vec<String> {
    let mut strings = Vec::new();
    unsafe {
        let mut value: *mut FcChar8 = ptr::null_mut();
        let mut index: c_int = 0;
        while FcPatternGetString(font, object.as_ptr() as *mut c_char, index, &mut value) ==
            FcResultMatch
        {
            if let Ok(string) = CStr::from_ptr(value as *const c_char).to_str() {
                strings.push(string.to_owned());
            }
            index += 1;
        }
    }
    strings
}

/// Whether any value of the string `object` of `font` satisfies `predicate`.
///
/// # Safety
///
/// `font` must be a valid pattern.
unsafe fn pattern_has_string(
    font: *mut FcPattern,
    object: &CStr,
    predicate: impl Fn(&[u8]) -> bool,
) -> bool {
    unsafe {
        let mut value: *mut FcChar8 = ptr::null_mut();
        let mut index: c_int = 0;
        while FcPatternGetString(font, object.as_ptr() as *mut c_char, index, &mut value) ==
            FcResultMatch
        {
            if predicate(CStr::from_ptr(value as *const c_char).to_bytes()) {
                return true;
            }
            index += 1;
        }
        false
    }
}

// Based on gfxPlatformGtk::GetCommonFallbackFonts() in Gecko
pub fn fallback_font_families(options: FallbackFontSelectionOptions) -> Vec<&'static str> {
    let mut families = Vec::new();
    if options.presentation_preference == EmojiPresentationPreference::Emoji {
        families.push("Noto Color Emoji");
    }

    add_noto_fallback_families(options.clone(), &mut families);

    if let Some(block) = options.character.block() {
        match block {
            // In Japanese typography, it is not common to use different fonts
            // for Kanji(Han), Hiragana, and Katakana within the same document.
            // We uniformly fallback to Japanese fonts when the document language is Japanese.
            _ if options.language == language!("ja") => {
                families.push("TakaoPGothic");
            },
            _ if matches!(
                Script::from(options.character),
                Script::Bopomofo | Script::Han
            ) && options.language != language!("ja") =>
            {
                families.push("WenQuanYi Micro Hei");
            },
            UnicodeBlock::HalfwidthandFullwidthForms |
            UnicodeBlock::EnclosedIdeographicSupplement => families.push("WenQuanYi Micro Hei"),
            UnicodeBlock::Hiragana |
            UnicodeBlock::Katakana |
            UnicodeBlock::KatakanaPhoneticExtensions => {
                families.push("TakaoPGothic");
            },
            _ => {},
        }
    }

    families.push("DejaVu Serif");
    families.push("FreeSerif");
    families.push("DejaVu Sans");
    families.push("DejaVu Sans Mono");
    families.push("FreeSans");
    families.push("Symbola");
    families.push("Droid Sans Fallback");

    families
}

pub(crate) fn default_system_generic_font_family(
    generic: GenericFontFamily,
) -> LowercaseFontFamilyName {
    let generic_string = match generic {
        GenericFontFamily::None | GenericFontFamily::Serif => c"serif",
        GenericFontFamily::SansSerif => c"sans-serif",
        GenericFontFamily::Monospace => c"monospace",
        GenericFontFamily::Cursive => c"cursive",
        GenericFontFamily::Fantasy => c"fantasy",
        GenericFontFamily::SystemUi => c"sans-serif",
    };

    let generic_name_ptr = generic_string.as_ptr();
    unsafe {
        let pattern = FcNameParse(generic_name_ptr as *mut FcChar8);
        FcConfigSubstitute(ptr::null_mut(), pattern, FcMatchPattern);
        FcDefaultSubstitute(pattern);

        let mut result = 0;
        let family_match = FcFontMatch(ptr::null_mut(), pattern, &mut result);

        if result == FcResultMatch {
            let mut match_string: *mut FcChar8 = ptr::null_mut();
            FcPatternGetString(
                family_match,
                FC_FAMILY.as_ptr() as *mut c_char,
                0,
                &mut match_string,
            );
            let family_name = CStr::from_ptr(match_string as *const c_char)
                .to_str()
                .expect("Font family name contains invalid UTF-8")
                .to_owned();

            FcPatternDestroy(family_match);
            FcPatternDestroy(pattern);

            return family_name.into();
        }

        FcPatternDestroy(family_match);
        FcPatternDestroy(pattern);
    }

    match generic {
        GenericFontFamily::None | GenericFontFamily::Serif => "Noto Serif",
        GenericFontFamily::SansSerif => "Noto Sans",
        GenericFontFamily::Monospace => "Deja Vu Sans Mono",
        GenericFontFamily::Cursive => "Comic Sans MS",
        GenericFontFamily::Fantasy => "Impact",
        GenericFontFamily::SystemUi => "Noto Sans",
    }
    .into()
}

fn font_style_from_fontconfig_pattern(pattern: *mut FcPattern) -> Option<FontStyle> {
    let mut slant: c_int = 0;
    unsafe {
        if FcResultMatch != FcPatternGetInteger(pattern, FC_SLANT.as_ptr(), 0, &mut slant) {
            return None;
        }
    }
    Some(match slant {
        FC_SLANT_ITALIC => FontStyle::ITALIC,
        FC_SLANT_OBLIQUE => FontStyle::OBLIQUE,
        _ => FontStyle::NORMAL,
    })
}

fn font_width_from_fontconfig_pattern(pattern: *mut FcPattern) -> Option<FontWidth> {
    let mut width: c_int = 0;
    unsafe {
        if FcResultMatch != FcPatternGetInteger(pattern, FC_WIDTH.as_ptr(), 0, &mut width) {
            return None;
        }
    }
    let mapping = [
        (FC_WIDTH_ULTRACONDENSED as f64, 0.5),
        (FC_WIDTH_EXTRACONDENSED as f64, 0.625),
        (FC_WIDTH_CONDENSED as f64, 0.75),
        (FC_WIDTH_SEMICONDENSED as f64, 0.875),
        (FC_WIDTH_NORMAL as f64, 1.0),
        (FC_WIDTH_SEMIEXPANDED as f64, 1.125),
        (FC_WIDTH_EXPANDED as f64, 1.25),
        (FC_WIDTH_EXTRAEXPANDED as f64, 1.50),
        (FC_WIDTH_ULTRAEXPANDED as f64, 2.00),
    ];

    let mapped_width = map_platform_values_to_style_values(&mapping, width as f64);
    Some(FontWidth::from_percentage(mapped_width as f32))
}

fn font_weight_from_fontconfig_pattern(pattern: *mut FcPattern) -> Option<FontWeight> {
    let mut weight: c_int = 0;
    unsafe {
        let result = FcPatternGetInteger(pattern, FC_WEIGHT.as_ptr(), 0, &mut weight);
        if result != FcResultMatch {
            return None;
        }
    }

    let mapping = [
        (0., 0.),
        (FC_WEIGHT_REGULAR as f64, 400_f64),
        (FC_WEIGHT_BOLD as f64, 700_f64),
        (FC_WEIGHT_EXTRABLACK as f64, 1000_f64),
    ];

    let mapped_weight = map_platform_values_to_style_values(&mapping, weight as f64);
    Some(FontWeight::from_float(mapped_weight as f32))
}

#[cfg(test)]
mod tests {
    use std::ffi::CStr;
    use std::ptr;

    use fontconfig_sys::constants::{FC_FAMILY, FC_FONTFORMAT, FC_FULLNAME, FC_POSTSCRIPT_NAME};
    use fontconfig_sys::{
        FcChar8, FcConfigGetCurrent, FcConfigGetFonts, FcPatternGetString, FcResultMatch,
        FcSetSystem,
    };
    use libc::c_char;

    use super::{
        for_each_local_font_face, local_font_faces, pattern_has_string, template_from_pattern,
    };

    /// The family names of the face named `name`, ignoring ASCII case, as the
    /// system font service's index finds it.
    fn find_local_font_face(name: &str) -> Option<Vec<String>> {
        let mut found = None;
        for_each_local_font_face(local_font_faces(), |names, _, family_names| {
            if found.is_none() && names.iter().any(|face| face.eq_ignore_ascii_case(name)) {
                found = Some(family_names);
            }
        });
        found
    }

    /// The full name and PostScript name of an installed face that
    /// `for_each_local_font_face` lists: one in a format FreeType can load,
    /// with a family and a template.
    fn some_named_face() -> Option<(String, String)> {
        unsafe {
            let font_set = FcConfigGetFonts(FcConfigGetCurrent(), FcSetSystem);
            if font_set.is_null() {
                return None;
            }
            let string = |font, object: &CStr| {
                let mut value: *mut FcChar8 = ptr::null_mut();
                (FcPatternGetString(font, object.as_ptr() as *mut c_char, 0, &mut value) ==
                    FcResultMatch)
                    .then(|| CStr::from_ptr(value as *const c_char).to_str().ok())
                    .flatten()
                    .map(str::to_owned)
            };
            (0..(*font_set).nfont as isize).find_map(|index| {
                let font = *(*font_set).fonts.offset(index);
                if !pattern_has_string(font, FC_FONTFORMAT, |format| {
                    matches!(format, b"TrueType" | b"CFF" | b"Type 1")
                }) {
                    return None;
                }
                string(font, FC_FAMILY)?;
                template_from_pattern(font)?;
                Some((
                    string(font, FC_FULLNAME)?,
                    string(font, FC_POSTSCRIPT_NAME)?,
                ))
            })
        }
    }

    #[test]
    fn local_faces_are_found_by_full_and_postscript_name_ignoring_ascii_case() {
        let Some((full_name, postscript_name)) = some_named_face() else {
            // No scalable fonts are installed.
            return;
        };
        for name in [
            full_name.to_ascii_uppercase(),
            postscript_name.to_ascii_lowercase(),
        ] {
            let found = find_local_font_face(&name);
            assert!(found.is_some(), "no face named {name:?}");
            assert!(!found.unwrap().is_empty(), "no family for {name:?}");
        }
        assert!(find_local_font_face("No Such Face Name 7f3a").is_none());
    }
}
