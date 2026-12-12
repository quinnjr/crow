/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ops::Deref;

use js::context::JSContext;
use satellite_macros::dom_struct;
use time::Duration;

use crate::base::cross_process_instant::CrossProcessInstant;
use crate::script::dom::bindings::codegen::Bindings::DocumentBinding::DocumentVisibilityState;
use crate::script::dom::bindings::codegen::Bindings::PerformanceEntryBinding::PerformanceEntryMethods;
use crate::script::dom::bindings::codegen::Bindings::VisibilityStateEntryBinding::VisibilityStateEntryMethods;
use crate::script::dom::bindings::num::Finite;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::performance::performanceentry::{EntryType, PerformanceEntry};
use crate::script_bindings::reflector::reflect_dom_object;

#[dom_struct]
pub(crate) struct VisibilityStateEntry {
    entry: PerformanceEntry,
}

impl VisibilityStateEntry {
    fn new_inherited(
        state: DocumentVisibilityState,
        timestamp: CrossProcessInstant,
    ) -> VisibilityStateEntry {
        let name = match state {
            DocumentVisibilityState::Visible => DOMString::from_static("visible"),
            DocumentVisibilityState::Hidden => DOMString::from_static("hidden"),
        };
        VisibilityStateEntry {
            entry: PerformanceEntry::new_inherited(
                name.into(),
                EntryType::VisibilityState,
                Some(timestamp),
                Duration::ZERO,
            ),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        state: DocumentVisibilityState,
        timestamp: CrossProcessInstant,
    ) -> DomRoot<VisibilityStateEntry> {
        reflect_dom_object(
            cx,
            Box::new(VisibilityStateEntry::new_inherited(state, timestamp)),
            global,
        )
    }
}

impl VisibilityStateEntryMethods<crate::script::DomTypeHolder> for VisibilityStateEntry {
    /// <https://html.spec.whatwg.org/multipage/#visibilitystateentry-name>
    fn Name(&self) -> DOMString {
        self.entry.Name()
    }

    /// <https://html.spec.whatwg.org/multipage/#visibilitystateentry-entrytype>
    fn EntryType(&self) -> DOMString {
        self.entry.EntryType()
    }

    /// <https://html.spec.whatwg.org/multipage/#visibilitystateentry-starttime>
    fn StartTime(&self, cx: &mut JSContext) -> Finite<f64> {
        self.entry.StartTime(cx)
    }

    /// <https://html.spec.whatwg.org/multipage/#visibilitystateentry-duration>
    fn Duration(&self, cx: &mut JSContext) -> u32 {
        *self.entry.Duration(cx).deref() as u32
    }
}
