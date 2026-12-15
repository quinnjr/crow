/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use satellite_macros::MallocSizeOf;
use serde::{Deserialize, Serialize};
use style::values::computed::font::SingleFontFamily;
use webrender_api::units::Au;
use webrender_api::{
    FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, FontVariation,
};

use crate::base::generic_channel::GenericSender;
use crate::base::id::PainterId;
use crate::fonts_traits::{FontDescriptor, FontIdentifier, FontTemplate};
use crate::profile_traits::mem::ReportsChan;

/// Commands that the `FontContext` sends to the `SystemFontService`.
#[derive(Debug, Deserialize, MallocSizeOf, Serialize)]
pub enum SystemFontServiceMessage {
    GetFontTemplates(
        Option<FontDescriptor>,
        SingleFontFamily,
        GenericSender<Vec<FontTemplate>>,
    ),
    /// Find the system font face that a `@font-face` `local()` source names.
    /// With `true`, wait for a final answer if the installed faces are still
    /// being indexed; otherwise answer from the faces indexed so far.
    GetLocalFontFace(String, bool, GenericSender<LocalFontFaceLookup>),
    GetFontInstance(
        PainterId,
        FontIdentifier,
        Au,
        FontInstanceOptions,
        FontInstancePlatformOptions,
        Vec<FontVariation>,
        GenericSender<FontInstanceKey>,
    ),
    PrefetchFontKeys(PainterId),
    GetFontKey(PainterId, GenericSender<FontKey>),
    GetFontInstanceKey(PainterId, GenericSender<FontInstanceKey>),
    CollectMemoryReport(ReportsChan),
    Exit(GenericSender<()>),
    Ping,
}

/// The answer to a `local()` lookup.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LocalFontFaceLookup {
    /// The face found, if any.
    pub face: Option<LocalFontFace>,
    /// Whether the answer is final. A lookup made without waiting while the
    /// installed faces are still being indexed is answered from those indexed
    /// so far; finding no face then may change.
    pub complete: bool,
}

/// A system font face found by name, for a `@font-face` `local()` source.
#[derive(Clone, Debug, Deserialize, MallocSizeOf, Serialize)]
pub struct LocalFontFace {
    pub template: FontTemplate,
    /// The names of the face's family, such as one per language, any of
    /// which the font allowlist may allow.
    pub family_names: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct SystemFontServiceProxySender(pub GenericSender<SystemFontServiceMessage>);
