/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::PermissionStatusBinding::{
    PermissionDescriptor, PermissionName, PermissionState, PermissionStatusMethods,
};
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::eventtarget::EventTarget;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::reflector::reflect_dom_object;

// https://w3c.github.io/permissions/#permissionstatus
#[dom_struct]
pub(crate) struct PermissionStatus {
    eventtarget: EventTarget,
    state: Cell<PermissionState>,
    query: Cell<PermissionName>,
}

impl PermissionStatus {
    pub(crate) fn new_inherited(query: PermissionName) -> PermissionStatus {
        PermissionStatus {
            eventtarget: EventTarget::new_inherited(),
            state: Cell::new(PermissionState::Denied),
            query: Cell::new(query),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        query: &PermissionDescriptor,
    ) -> DomRoot<PermissionStatus> {
        reflect_dom_object(
            cx,
            Box::new(PermissionStatus::new_inherited(query.name)),
            global,
        )
    }

    pub(crate) fn set_state(&self, state: PermissionState) {
        self.state.set(state);
    }

    pub(crate) fn get_query(&self) -> PermissionName {
        self.query.get()
    }
}

impl PermissionStatusMethods<crate::script::DomTypeHolder> for PermissionStatus {
    /// <https://w3c.github.io/permissions/#dom-permissionstatus-state>
    fn State(&self) -> PermissionState {
        self.state.get()
    }

    // https://w3c.github.io/permissions/#dom-permissionstatus-onchange
    event_handler!(change, GetOnchange, SetOnchange);
}
