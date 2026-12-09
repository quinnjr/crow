/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod font;
mod freetype_face;

#[cfg(any(
    all(target_os = "linux", not(target_env = "ohos"), not(ohos_mock)),
    target_os = "freebsd"
))]
pub mod font_list;

#[cfg(target_os = "android")]
mod android {
    pub mod font_list;
    mod xml;
}
#[cfg(target_os = "android")]
pub use self::android::font_list;

#[cfg(any(target_env = "ohos", ohos_mock))]
mod ohos {
    mod font_cache;
    pub mod font_list;
}
#[cfg(any(target_env = "ohos", ohos_mock))]
pub use self::ohos::font_list;

mod library_handle;

/// The listed face whose full name or PostScript name is `name`, ignoring
/// ASCII case, and the name of its family, for a `@font-face` `local()`
/// source, found by reading the `name` table of every listed face. For font
/// lists that do not index faces by name.
/// <https://drafts.csswg.org/css-fonts/#src-desc>
#[cfg(any(target_os = "android", target_env = "ohos", ohos_mock))]
pub(crate) fn find_local_font_face_in_name_tables(
    name: &str,
) -> Option<(fonts_traits::FontTemplate, String)> {
    let mut families = Vec::new();
    font_list::for_each_available_family(|family| families.push(family.to_owned()));
    families.into_iter().find_map(|family| {
        let mut found = None;
        font_list::for_each_variation(&family, |template| {
            if found.is_none() && face_is_named(&template, name) {
                found = Some(template);
            }
        });
        found.map(|template| (template, family))
    })
}

#[cfg(any(target_os = "android", target_env = "ohos", ohos_mock))]
fn face_is_named(template: &fonts_traits::FontTemplate, name: &str) -> bool {
    use read_fonts::types::NameId;
    use read_fonts::{FileRef, TableProvider};

    let fonts_traits::FontIdentifier::Local(identifier) = template.identifier() else {
        return false;
    };
    let Ok(file) = std::fs::File::open(&*identifier.path) else {
        return false;
    };
    // SAFETY: the map is only read here, and system font files are not
    // expected to change while it is.
    let Ok(data) = (unsafe { memmap2::Mmap::map(&file) }) else {
        return false;
    };
    let font = match FileRef::new(data.as_ref()) {
        Ok(FileRef::Font(font)) => font,
        Ok(FileRef::Collection(collection)) => {
            match collection.get(u32::from(identifier.face_index)) {
                Ok(font) => font,
                Err(_) => return false,
            }
        },
        Err(_) => return false,
    };
    let Ok(names) = font.name() else {
        return false;
    };
    names
        .name_record()
        .iter()
        .filter(|record| {
            matches!(
                record.name_id(),
                NameId::FULL_NAME | NameId::POSTSCRIPT_NAME
            )
        })
        .filter_map(|record| record.string(names.string_data()).ok())
        .any(|value| value.to_string().eq_ignore_ascii_case(name))
}
