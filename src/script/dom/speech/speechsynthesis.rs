/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::SpeechSynthesisBinding::SpeechSynthesisMethods;
use crate::script::dom::eventtarget::EventTarget;
use crate::script::dom::speech::speechsynthesisutterance::SpeechSynthesisUtterance;
use crate::script::dom::speech::speechsynthesisvoice::SpeechSynthesisVoice;
use crate::script::dom::types::Window;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::script_bindings::root::DomRoot;

/// <https://webaudio.github.io/web-speech-api/#speechsynthesis>
#[dom_struct]
pub(crate) struct SpeechSynthesis {
    eventtarget: EventTarget,
}

impl SpeechSynthesis {
    fn new_inherited() -> SpeechSynthesis {
        SpeechSynthesis {
            eventtarget: EventTarget::new_inherited(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &Window) -> DomRoot<SpeechSynthesis> {
        reflect_dom_object(cx, Box::new(SpeechSynthesis::new_inherited()), global)
    }
}

impl SpeechSynthesisMethods<crate::script::DomTypeHolder> for SpeechSynthesis {
    /// <https://webaudio.github.io/web-speech-api/#dom-speechsynthesis-cancel>
    fn Cancel(&self) {}

    /// <https://webaudio.github.io/web-speech-api/#dom-speechsynthesis-pause>
    fn Pause(&self) {}

    /// <https://webaudio.github.io/web-speech-api/#dom-speechsynthesis-resume>
    fn Resume(&self) {}

    /// <https://webaudio.github.io/web-speech-api/#dom-speechsynthesis-getvoices>
    fn GetVoices(&self) -> Vec<DomRoot<SpeechSynthesisVoice>> {
        vec![]
    }

    /// <https://webaudio.github.io/web-speech-api/#dom-speechsynthesis-speak>
    fn Speak(&self, _utterance: &SpeechSynthesisUtterance) {}
}
