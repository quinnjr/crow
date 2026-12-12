/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fmt;

use satellite_macros::dom_struct;

use crate::script::conversions::Convert;
use crate::script::dom::bindings::codegen::Bindings::TrustedHTMLBinding::TrustedHTMLMethods;
use crate::script::dom::bindings::codegen::UnionTypes::{
    TrustedHTMLOrNullIsEmptyString, TrustedHTMLOrString,
};
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::trustedtypes::trustedtypepolicy::TrustedType;
use crate::script::dom::trustedtypes::trustedtypepolicyfactory::{
    DEFAULT_SCRIPT_SINK_GROUP, TrustedTypePolicyFactory,
};
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub struct TrustedHTML {
    reflector_: Reflector,

    data: TracedDOMString,
}

impl TrustedHTML {
    fn new_inherited(data: DOMString) -> Self {
        Self {
            reflector_: Reflector::new(),
            data: data.traced(),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        data: DOMString,
        global: &GlobalScope,
    ) -> DomRoot<Self> {
        reflect_dom_object(cx, Box::new(Self::new_inherited(data)), global)
    }

    pub(crate) fn get_trusted_type_compliant_string(
        cx: &mut js::context::JSContext,
        global: &GlobalScope,
        value: TrustedHTMLOrString,
        sink: &str,
    ) -> Fallible<DOMString> {
        match value {
            TrustedHTMLOrString::String(value) => {
                TrustedTypePolicyFactory::get_trusted_type_compliant_string(
                    cx,
                    TrustedType::TrustedHTML,
                    global,
                    value,
                    sink,
                    DEFAULT_SCRIPT_SINK_GROUP,
                )
            },

            TrustedHTMLOrString::TrustedHTML(trusted_html) => Ok(trusted_html.data.clone().root()),
        }
    }

    pub(crate) fn data(&self) -> &TracedDOMString {
        &self.data
    }
}

impl fmt::Display for TrustedHTML {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.data.str())
    }
}

impl TrustedHTMLMethods<crate::script::DomTypeHolder> for TrustedHTML {
    /// <https://www.w3.org/TR/trusted-types/#trustedhtml-stringification-behavior>
    fn Stringifier(&self) -> DOMString {
        self.data.clone().root()
    }

    /// <https://www.w3.org/TR/trusted-types/#dom-trustedhtml-tojson>
    fn ToJSON(&self) -> DOMString {
        self.data.clone().root()
    }
}

impl Convert<TrustedHTMLOrString> for TrustedHTMLOrNullIsEmptyString {
    fn convert(self) -> TrustedHTMLOrString {
        match self {
            TrustedHTMLOrNullIsEmptyString::TrustedHTML(trusted_html) => {
                TrustedHTMLOrString::TrustedHTML(trusted_html)
            },
            TrustedHTMLOrNullIsEmptyString::NullIsEmptyString(str) => {
                TrustedHTMLOrString::String(str)
            },
        }
    }
}
