/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use app_units::Au;
use style::computed_values::font_optical_sizing::T as FontOpticalSizing;
use style::properties::longhands::font_variant_caps::computed_value::T as FontVariantCaps;
use style::values::computed::font::{
    FamilyName, FontFamilyNameSyntax, GenericFontFamily, SingleFontFamily,
};
use style::values::computed::{
    FontStyle as ServoFontStyle, FontSynthesis, FontSynthesisStyle, FontWeight,
    FontWidth as ServoFontWidth,
};

use crate::fonts::{FontContext, FontDescriptor, FontFamilyDescriptor, FontSearchScope};
use crate::net_traits::image_cache::{FontResolver, SvgFontFace, SvgFontRequest};

/// Resolves the fonts used by text in SVG images through the [`FontContext`], so that
/// they are the same fonts the rest of the page uses.
#[derive(MallocSizeOf)]
pub struct SvgFontResolver {
    #[conditional_malloc_size_of]
    context: Arc<FontContext>,
}

impl SvgFontResolver {
    pub(crate) fn new(context: Arc<FontContext>) -> Self {
        Self { context }
    }
}

fn font_descriptor(request: &SvgFontRequest) -> FontDescriptor {
    FontDescriptor {
        weight: FontWeight::from_float(request.weight as f32),
        width: ServoFontWidth::NORMAL,
        style: if request.italic {
            ServoFontStyle::ITALIC
        } else {
            ServoFontStyle::normal()
        },
        variant: FontVariantCaps::Normal,
        pt_size: Au::from_px(16),
        variation_settings: vec![],
        synthesis_weight: FontSynthesis::Auto,
        synthesis_style: FontSynthesisStyle::Auto,
        optical_sizing: FontOpticalSizing::Auto,
    }
}

fn single_font_family(family: &str) -> SingleFontFamily {
    let generic = match family.to_ascii_lowercase().as_str() {
        "serif" => GenericFontFamily::Serif,
        "sans-serif" => GenericFontFamily::SansSerif,
        "cursive" => GenericFontFamily::Cursive,
        "fantasy" => GenericFontFamily::Fantasy,
        "monospace" => GenericFontFamily::Monospace,
        _ => {
            return SingleFontFamily::FamilyName(FamilyName {
                name: family.into(),
                syntax: FontFamilyNameSyntax::Quoted,
            });
        },
    };
    SingleFontFamily::Generic(generic)
}

/// The most families of a request that are looked up.
const MAX_FAMILIES: usize = 16;

impl FontResolver for SvgFontResolver {
    fn resolve(&self, request: &SvgFontRequest) -> Option<SvgFontFace> {
        let font_descriptor = font_descriptor(request);

        // Text that names no family, or only families that are not available, uses the
        // default sans-serif font.
        // Each family is a font lookup, so a long list is cut short.
        let families = request
            .families
            .iter()
            .take(MAX_FAMILIES)
            .map(String::as_str)
            .chain(std::iter::once("sans-serif"));

        for family in families {
            let family_descriptor =
                FontFamilyDescriptor::new(single_font_family(family), FontSearchScope::Any);

            let Some(font_template) = self
                .context
                .matching_templates(&font_descriptor, &family_descriptor)
                .into_iter()
                .next()
            else {
                log::debug!("No font template for family {family:?} of {request:?}");
                continue;
            };

            let Some(font_ref) = self.context.font(font_template, &font_descriptor) else {
                continue;
            };

            let Ok(data_and_index) = font_ref.font_data_and_index() else {
                continue;
            };
            return Some(SvgFontFace {
                data: Arc::new(data_and_index.data.clone()),
                index: data_and_index.index,
            });
        }

        None
    }
}
