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

/// Calls `callback` with the full font names and PostScript names of each
/// listed face, its template, and the names of its family, for matching
/// `@font-face` `local()` sources, by reading the `name` table of every listed
/// face. For font lists that do not record those names.
/// <https://drafts.csswg.org/css-fonts/#src-desc>
#[cfg(any(target_os = "android", target_env = "ohos", ohos_mock))]
pub(crate) fn for_each_local_font_face_in_name_tables<F>(mut callback: F)
where
    F: FnMut(Vec<String>, crate::fonts_traits::FontTemplate, Vec<String>),
{
    let mut families = Vec::new();
    font_list::for_each_available_family(|family| families.push(family.to_owned()));
    // Every family and alias that reaches a face, as family matching would
    // find it by any of them, in the order the faces are first found; and
    // each face's name table read once, however many families reach it.
    let mut faces: Vec<(crate::fonts_traits::FontTemplate, Vec<String>)> = Vec::new();
    let mut face_indices: std::collections::HashMap<(String, u16, u16), usize> = Default::default();
    for family in families {
        font_list::for_each_variation(&family, |template| {
            let crate::fonts_traits::FontIdentifier::Local(identifier) = template.identifier()
            else {
                return;
            };
            let key = (
                identifier.path.to_string(),
                identifier.face_index,
                identifier.named_instance_index,
            );
            let index = *face_indices.entry(key).or_insert_with(|| {
                faces.push((template.clone(), Vec::new()));
                faces.len() - 1
            });
            let family_names = &mut faces[index].1;
            if !family_names.contains(&family) {
                family_names.push(family.clone());
            }
        });
    }
    for (template, family_names) in faces {
        let names = face_names(&template);
        if !names.is_empty() {
            callback(names, template, family_names);
        }
    }
}

/// The full font names and PostScript names in the `name` table of the face
/// that `template` describes. Also built for tests on Linux, which check it
/// against the names fontconfig gives each face.
#[cfg(any(
    target_os = "android",
    target_env = "ohos",
    ohos_mock,
    all(test, target_os = "linux")
))]
fn face_names(template: &crate::fonts_traits::FontTemplate) -> Vec<String> {
    use read_fonts::types::NameId;
    use read_fonts::{FileRef, TableProvider};

    let crate::fonts_traits::FontIdentifier::Local(identifier) = template.identifier() else {
        return Vec::new();
    };
    let Ok(file) = std::fs::File::open(&*identifier.path) else {
        return Vec::new();
    };
    // SAFETY: the map is only read here, and system font files are not
    // expected to change while it is.
    let Ok(data) = (unsafe { memmap2::Mmap::map(&file) }) else {
        return Vec::new();
    };
    let font = match FileRef::new(data.as_ref()) {
        Ok(FileRef::Font(font)) => font,
        Ok(FileRef::Collection(collection)) => {
            match collection.get(u32::from(identifier.face_index)) {
                Ok(font) => font,
                Err(_) => return Vec::new(),
            }
        },
        Err(_) => return Vec::new(),
    };
    let Ok(names) = font.name() else {
        return Vec::new();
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
        .map(|value| value.to_string())
        .collect()
}

#[cfg(all(test, target_os = "linux", not(target_env = "ohos"), not(ohos_mock)))]
mod tests {
    use super::face_names;
    use super::font_list::{for_each_local_font_face, local_font_faces};
    use crate::fonts_traits::FontIdentifier;

    /// The name tables of a font collection's later faces must be read from
    /// those faces, not the first: Android and OHOS find `local()` faces by
    /// these names. fontconfig reads the same tables, so its names for a face
    /// must be among them.
    #[test]
    fn name_tables_give_each_face_of_a_collection_its_own_names() {
        let mut compared = 0;
        for_each_local_font_face(local_font_faces(), |names, template, _| {
            let FontIdentifier::Local(identifier) = template.identifier() else {
                return;
            };
            // Only later faces of collections, and not named instances of
            // variable fonts, which have names of their own outside the name
            // table and which Android and OHOS do not list. A few are enough.
            if identifier.face_index == 0 || identifier.named_instance_index != 0 || compared >= 50
            {
                return;
            }
            let table_names = face_names(&template);
            assert!(
                names.iter().any(|name| table_names.contains(name)),
                "{:?} face {}: the name table gives {table_names:?}, fontconfig {names:?}",
                identifier.path,
                identifier.face_index,
            );
            compared += 1;
        });
    }
}
