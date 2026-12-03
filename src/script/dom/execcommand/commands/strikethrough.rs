/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;

use crate::script::dom::document::Document;
use crate::script::dom::execcommand::basecommand::CommandName;
use crate::script::dom::execcommand::execcommands::DocumentExecCommandSupport;
use crate::script::dom::selection::Selection;
use crate::script_bindings::str::DOMString;

/// <https://w3c.github.io/editing/docs/execCommand/#the-strikethrough-command>
pub(crate) fn execute_strikethrough_command(
    cx: &mut JSContext,
    document: &Document,
    selection: &Selection,
) -> bool {
    // > If queryCommandState("strikethrough") returns true, set the selection's value to null.
    // > Otherwise set the selection's value to "line-through". Either way, return true.
    let value = (!document.command_state_for_command(cx, DOMString::from_static("strikethrough")))
        .then_some(DOMString::from_static("line-through"));
    selection.set_the_selection_value(cx, value, CommandName::Strikethrough, document);

    true
}
