/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::{JSContext, NoGC};
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::PluginArrayBinding::PluginArrayMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::plugin::Plugin;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct PluginArray {
    reflector_: Reflector,
}

impl PluginArray {
    pub(crate) fn new_inherited() -> PluginArray {
        PluginArray {
            reflector_: Reflector::new(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<PluginArray> {
        reflect_dom_object(cx, Box::new(PluginArray::new_inherited()), global)
    }
}

impl PluginArrayMethods<crate::script::DomTypeHolder> for PluginArray {
    /// <https://html.spec.whatwg.org/multipage/#dom-pluginarray-refresh>
    fn Refresh(&self, _reload: bool) {}

    /// <https://html.spec.whatwg.org/multipage/#dom-pluginarray-length>
    fn Length(&self) -> u32 {
        0
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-pluginarray-item>
    fn Item(&self, _index: u32) -> Option<DomRoot<Plugin>> {
        None
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-pluginarray-nameditem>
    fn NamedItem(&self, _name: DOMString) -> Option<DomRoot<Plugin>> {
        None
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-pluginarray-item>
    fn IndexedGetter(&self, _index: u32) -> Option<DomRoot<Plugin>> {
        None
    }

    // check-tidy: no specs after this line
    fn NamedGetter(&self, _name: DOMString) -> Option<DomRoot<Plugin>> {
        None
    }

    /// <https://heycam.github.io/webidl/#dfn-supported-property-names>
    fn SupportedPropertyNames(&self, _: &NoGC) -> Vec<DOMString> {
        vec![]
    }
}
