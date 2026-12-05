/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::script::dom::html::form_controls::input_type::SpecificInputType;
use crate::script::dom::input_type::text_input_widget::TextInputWidget;
use crate::script_bindings::cell::DomRefCell;

#[derive(Default, JSTraceable, MallocSizeOf, PartialEq)]
pub(crate) struct HiddenInputType();

impl SpecificInputType for HiddenInputType {
    fn text_input_widget(&self) -> Option<&DomRefCell<TextInputWidget>> {
        None
    }
}
