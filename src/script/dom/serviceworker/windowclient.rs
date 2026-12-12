/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::client::Client;
use crate::script::dom::promise::{Promise, RootedPromise};
use crate::script_bindings::codegen::GenericBindings::WindowClientBinding::WindowClientMethods;
use crate::script_bindings::str::USVString;

#[dom_struct]
pub(crate) struct WindowClient {
    client: Client,
}

impl WindowClientMethods<crate::script::DomTypeHolder> for WindowClient {
    /// <https://w3c.github.io/ServiceWorker/#dom-windowclient-focus>
    fn Focus(&self, cx: &mut JSContext) -> RootedPromise {
        // TODO: Implement
        Promise::new(cx, &self.global())
    }

    /// <https://w3c.github.io/ServiceWorker/#dom-windowclient-navigate>
    fn Navigate(&self, cx: &mut JSContext, _url: USVString) -> RootedPromise {
        // TODO: Implement
        Promise::new(cx, &self.global())
    }
}
