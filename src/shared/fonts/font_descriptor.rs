/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ops::{Deref, RangeInclusive};

use satellite_macros::MallocSizeOf;
use serde::{Deserialize, Serialize};
use style::computed_values::font_optical_sizing::T as FontOpticalSizing;
use style::computed_values::font_variant_caps::T as FontVariantCaps;
use style::font_face::{
    ComputedFontStyleRange, ComputedFontWeightRange, ComputedFontWidthRange, Descriptors,
    FontStyleRange, FontWeightRange, FontWidthRange,
};
use style::properties::style_structs::Font as FontStyleStruct;
use style::stylesheets::FontFaceRule;
use style::values::computed::{
    Au, FontStyle, FontSynthesis, FontSynthesisStyle, FontWeight, FontWidth,
};
use webrender_api::FontVariation;

/// `FontDescriptor` describes the parameters of a `Font`. It represents rendering a given font
/// template at a particular size, with a particular font-variant-caps applied, etc. This contrasts
/// with `FontTemplateDescriptor` in that the latter represents only the parameters inherent in the
/// font data (weight, stretch, etc.).
#[derive(Clone, Debug, Deserialize, Hash, MallocSizeOf, PartialEq, Serialize)]
pub struct FontDescriptor {
    pub weight: FontWeight,
    pub width: FontWidth,
    pub style: FontStyle,
    pub variant: FontVariantCaps,
    pub pt_size: Au,
    /// The value of the `@font-variation-settings` property.
    ///
    /// This does not include synthesized variations from `font-style`, `font-stretch` etc.
    pub variation_settings: Vec<FontVariation>,
    pub synthesis_weight: FontSynthesis,
    pub synthesis_style: FontSynthesisStyle,
    pub optical_sizing: FontOpticalSizing,
}

impl Eq for FontDescriptor {}

impl FontDescriptor {
    /// The descriptor's fields as bytes in a fixed form, for hashing into
    /// values that must stay the same in later builds, as `Debug` output need
    /// not: the size in app units, the weight, width and oblique angle as
    /// `f32` bits (italic as NaN), the caps variant, the synthesis and
    /// optical sizing flags, and each variation's tag and value.
    pub fn stable_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24 + 8 * self.variation_settings.len());
        bytes.extend_from_slice(&self.pt_size.0.to_le_bytes());
        bytes.extend_from_slice(&self.weight.value().to_bits().to_le_bytes());
        bytes.extend_from_slice(&self.width.to_percentage().0.to_bits().to_le_bytes());
        let style = if self.style == FontStyle::ITALIC {
            f32::NAN
        } else {
            self.style.oblique_degrees()
        };
        bytes.extend_from_slice(&style.to_bits().to_le_bytes());
        bytes.push(self.variant as u8);
        bytes.push(matches!(self.synthesis_weight, FontSynthesis::Auto) as u8);
        bytes.push((self.optical_sizing == FontOpticalSizing::Auto) as u8);
        for variation in &self.variation_settings {
            bytes.extend_from_slice(&variation.tag.to_le_bytes());
            bytes.extend_from_slice(&variation.value.to_bits().to_le_bytes());
        }
        bytes
    }
}

impl<'a> From<&'a FontStyleStruct> for FontDescriptor {
    fn from(style: &'a FontStyleStruct) -> Self {
        let variation_settings = &style.font_variation_settings.0;
        let variation_settings = variation_settings
            .into_iter()
            .map(|setting| FontVariation {
                tag: setting.tag.0,
                value: setting.value,
            })
            .collect();
        FontDescriptor {
            weight: style.font_weight,
            width: style.font_width,
            style: style.font_style,
            variant: style.font_variant_caps,
            pt_size: Au::from_f32_px(style.font_size.computed_size().px()),
            variation_settings,
            synthesis_weight: style.font_synthesis_weight,
            synthesis_style: style.font_synthesis_style,
            optical_sizing: style.font_optical_sizing,
        }
    }
}

/// This data structure represents the various optional descriptors that can be
/// applied to a `@font-face` rule in CSS. These are used to create a [`FontTemplate`]
/// from the given font data used as the source of the `@font-face` rule. If values
/// like weight, stretch, and style are not specified they are initialized based
/// on the contents of the font itself.
#[derive(Clone, Debug, Default, Deserialize, MallocSizeOf, Serialize)]
pub struct CSSFontFaceDescriptors {
    pub family_name: LowercaseFontFamilyName,
    pub weight: Option<ComputedFontWeightRange>,
    pub width: Option<ComputedFontWidthRange>,
    pub style: Option<ComputedFontStyleRange>,
    pub unicode_range: Option<Vec<RangeInclusive<u32>>>,
}

impl CSSFontFaceDescriptors {
    pub fn new(family_name: &str) -> Self {
        CSSFontFaceDescriptors {
            family_name: family_name.into(),
            ..Default::default()
        }
    }
}

impl From<&Descriptors> for CSSFontFaceDescriptors {
    fn from(descriptors: &Descriptors) -> Self {
        let family_name = descriptors
            .font_family
            .as_ref()
            .expect("Expected rule to contain a font family.")
            .name
            .clone();
        let weight = descriptors
            .font_weight
            .as_ref()
            .and_then(FontWeightRange::compute);
        let width = descriptors
            .font_width
            .as_ref()
            .and_then(FontWidthRange::compute);
        let style = descriptors
            .font_style
            .as_ref()
            .and_then(FontStyleRange::compute);
        let unicode_range = descriptors
            .unicode_range
            .as_ref()
            .map(|ranges| ranges.iter().map(|range| range.start..=range.end).collect());

        CSSFontFaceDescriptors {
            family_name: family_name.into(),
            weight,
            width,
            style,
            unicode_range,
        }
    }
}

impl From<&FontFaceRule> for CSSFontFaceDescriptors {
    fn from(rule: &FontFaceRule) -> Self {
        (&rule.descriptors).into()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, Hash, MallocSizeOf, PartialEq, Serialize)]
pub struct LowercaseFontFamilyName {
    inner: String,
}

impl<T: AsRef<str>> From<T> for LowercaseFontFamilyName {
    fn from(value: T) -> Self {
        LowercaseFontFamilyName {
            inner: value.as_ref().to_lowercase(),
        }
    }
}

impl Deref for LowercaseFontFamilyName {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        &self.inner
    }
}

impl std::fmt::Display for LowercaseFontFamilyName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.inner.fmt(f)
    }
}
