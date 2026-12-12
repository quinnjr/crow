/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::WorkerLocationBinding::WorkerLocationMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::USVString;
use crate::script::dom::urlhelper::UrlHelper;
use crate::script::dom::workerglobalscope::WorkerGlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};
use crate::url::{ImmutableOrigin, ServoUrl};

/// <https://html.spec.whatwg.org/multipage/#worker-locations>
#[dom_struct]
pub(crate) struct WorkerLocation {
    reflector_: Reflector,
    #[no_trace]
    url: ServoUrl,
}

impl WorkerLocation {
    fn new_inherited(url: ServoUrl) -> WorkerLocation {
        WorkerLocation {
            reflector_: Reflector::new(),
            url,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &WorkerGlobalScope,
        url: ServoUrl,
    ) -> DomRoot<WorkerLocation> {
        reflect_dom_object(cx, Box::new(WorkerLocation::new_inherited(url)), global)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-origin>
    #[expect(dead_code)]
    pub(crate) fn origin(&self) -> ImmutableOrigin {
        self.url.origin()
    }
}

impl WorkerLocationMethods<crate::script::DomTypeHolder> for WorkerLocation {
    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-hash>
    fn Hash(&self) -> USVString {
        UrlHelper::Hash(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-host>
    fn Host(&self) -> USVString {
        UrlHelper::Host(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-hostname>
    fn Hostname(&self) -> USVString {
        UrlHelper::Hostname(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-href>
    fn Href(&self) -> USVString {
        UrlHelper::Href(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-origin>
    fn Origin(&self) -> USVString {
        UrlHelper::Origin(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-pathname>
    fn Pathname(&self) -> USVString {
        UrlHelper::Pathname(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-port>
    fn Port(&self) -> USVString {
        UrlHelper::Port(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-protocol>
    fn Protocol(&self) -> USVString {
        UrlHelper::Protocol(&self.url)
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-workerlocation-search>
    fn Search(&self) -> USVString {
        UrlHelper::Search(&self.url)
    }
}
