/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::MimeTypeBinding::MimeTypeMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::plugin::Plugin;
use crate::script_bindings::reflector::Reflector;

#[dom_struct]
pub(crate) struct MimeType {
    reflector_: Reflector,
}

impl MimeTypeMethods<crate::script::DomTypeHolder> for MimeType {
    /// <https://html.spec.whatwg.org/multipage/#dom-mimetype-type>
    fn Type(&self) -> DOMString {
        unreachable!()
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-mimetype-description>
    fn Description(&self) -> DOMString {
        unreachable!()
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-mimetype-suffixes>
    fn Suffixes(&self) -> DOMString {
        unreachable!()
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-mimetype-enabledplugin>
    fn EnabledPlugin(&self) -> DomRoot<Plugin> {
        unreachable!()
    }
}
