/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::media::streams::device_monitor::MediaDeviceKind as ServoMediaDeviceKind;
use crate::script::conversions::Convert;
use crate::script::dom::bindings::codegen::Bindings::MediaDeviceInfoBinding::{
    MediaDeviceInfoMethods, MediaDeviceKind,
};
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct MediaDeviceInfo {
    reflector_: Reflector,
    device_id: TracedDOMString,
    kind: MediaDeviceKind,
    label: TracedDOMString,
    group_id: TracedDOMString,
}

impl MediaDeviceInfo {
    fn new_inherited(
        device_id: &str,
        kind: MediaDeviceKind,
        label: &str,
        group_id: &str,
    ) -> MediaDeviceInfo {
        MediaDeviceInfo {
            reflector_: Reflector::new(),
            device_id: DOMString::from(device_id).traced(),
            kind,
            label: DOMString::from(label).traced(),
            group_id: DOMString::from(group_id).traced(),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        device_id: &str,
        kind: MediaDeviceKind,
        label: &str,
        group_id: &str,
    ) -> DomRoot<MediaDeviceInfo> {
        reflect_dom_object(
            cx,
            Box::new(MediaDeviceInfo::new_inherited(
                device_id, kind, label, group_id,
            )),
            global,
        )
    }
}

impl MediaDeviceInfoMethods<crate::script::DomTypeHolder> for MediaDeviceInfo {
    /// <https://w3c.github.io/mediacapture-main/#dom-mediadeviceinfo-deviceid>
    fn DeviceId(&self) -> DOMString {
        self.device_id.clone().root()
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediadeviceinfo-kind>
    fn Kind(&self) -> MediaDeviceKind {
        self.kind
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediadeviceinfo-label>
    fn Label(&self) -> DOMString {
        self.label.clone().root()
    }

    /// <https://w3c.github.io/mediacapture-main/#dom-mediadeviceinfo-groupid>
    fn GroupId(&self) -> DOMString {
        self.group_id.clone().root()
    }
}

impl Convert<MediaDeviceKind> for ServoMediaDeviceKind {
    fn convert(self) -> MediaDeviceKind {
        match self {
            ServoMediaDeviceKind::AudioInput => MediaDeviceKind::Audioinput,
            ServoMediaDeviceKind::AudioOutput => MediaDeviceKind::Audiooutput,
            ServoMediaDeviceKind::VideoInput => MediaDeviceKind::Videoinput,
        }
    }
}
