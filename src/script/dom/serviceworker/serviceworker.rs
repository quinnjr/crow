/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use js::context::JSContext;
use js::jsapi::JSObject;
use js::rust::{CustomAutoRooterGuard, HandleValue};
use satellite_macros::dom_struct;

use crate::base::id::ServiceWorkerId;
use crate::constellation_traits::{
    DOMMessage, ScriptToConstellationMessage, ServiceWorkerState as ConstellationServiceWorkerState,
};
use crate::script::dom::abstractworker::SimpleWorkerErrorHandler;
use crate::script::dom::bindings::codegen::Bindings::MessagePortBinding::StructuredSerializeOptions;
use crate::script::dom::bindings::codegen::Bindings::ServiceWorkerBinding::{
    ServiceWorkerMethods, ServiceWorkerState,
};
use crate::script::dom::bindings::error::{Error, ErrorResult};
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::refcounted::Trusted;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::USVString;
use crate::script::dom::bindings::structuredclone;
use crate::script::dom::eventtarget::EventTarget;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::serviceworkercontainer::blocks_third_party_service_workers;
use crate::script::tasks::task::TaskOnce;
use crate::script_bindings::cell::DomRefCell;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::url::ServoUrl;

pub(crate) type TrustedServiceWorkerAddress = Trusted<ServiceWorker>;

#[dom_struct]
pub(crate) struct ServiceWorker {
    eventtarget: EventTarget,
    script_url: DomRefCell<String>,
    #[no_trace]
    scope_url: ServoUrl,
    state: Cell<ServiceWorkerState>,
    #[no_trace]
    worker_id: ServiceWorkerId,
}

impl ServiceWorker {
    fn new_inherited(
        script_url: &str,
        scope_url: ServoUrl,
        worker_id: ServiceWorkerId,
    ) -> ServiceWorker {
        ServiceWorker {
            eventtarget: EventTarget::new_inherited(),
            script_url: DomRefCell::new(String::from(script_url)),
            state: Cell::new(ServiceWorkerState::Installing),
            scope_url,
            worker_id,
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        global: &GlobalScope,
        script_url: ServoUrl,
        scope_url: ServoUrl,
        worker_id: ServiceWorkerId,
    ) -> DomRoot<ServiceWorker> {
        reflect_dom_object(
            cx,
            Box::new(ServiceWorker::new_inherited(
                script_url.as_str(),
                scope_url,
                worker_id,
            )),
            global,
        )
    }

    pub(crate) fn dispatch_simple_error(cx: &mut JSContext, address: TrustedServiceWorkerAddress) {
        let service_worker = address.root();
        service_worker.upcast().fire_event(cx, atom!("error"));
    }

    pub(crate) fn get_script_url(&self) -> ServoUrl {
        ServoUrl::parse(&self.script_url.borrow().clone()).unwrap()
    }

    pub(crate) fn set_state(&self, state: ConstellationServiceWorkerState) {
        match state {
            ConstellationServiceWorkerState::Parsed => {
                debug_assert!(false, "An update is never for the parsed state.")
            },
            ConstellationServiceWorkerState::Installing => {
                self.state.set(ServiceWorkerState::Installing);
            },
            ConstellationServiceWorkerState::Installed => {
                self.state.set(ServiceWorkerState::Installed);
            },
            ConstellationServiceWorkerState::Activating => {
                self.state.set(ServiceWorkerState::Activating);
            },
            ConstellationServiceWorkerState::Activated => {
                self.state.set(ServiceWorkerState::Activated);
            },
            ConstellationServiceWorkerState::Redundant => {
                self.state.set(ServiceWorkerState::Redundant);
            },
        }
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-postmessage>
    fn post_message_impl(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        transfer: CustomAutoRooterGuard<Vec<*mut JSObject>>,
    ) -> ErrorResult {
        // Step 1
        if let ServiceWorkerState::Redundant = self.state.get() {
            return Err(Error::InvalidState(None));
        }
        // Satellite: A document that may not use service workers can't message one.
        if blocks_third_party_service_workers(&self.global()) {
            return Err(Error::Security(Some(
                "Cannot message a ServiceWorker from a third-party context".into(),
            )));
        }
        // Step 7
        let data = structuredclone::write(cx, message, Some(transfer))?;
        let incumbent = GlobalScope::incumbent().expect("no incumbent global?");
        let pipeline_id = incumbent.pipeline_id();
        let msg_vec = DOMMessage {
            origin: incumbent.origin().immutable().clone(),
            pipeline_id,
            data,
        };
        let _ = self.global().script_to_constellation_chan().send(
            ScriptToConstellationMessage::ForwardDOMMessage(msg_vec, self.scope_url.clone()),
        );
        Ok(())
    }
}

impl ServiceWorkerMethods<crate::script::DomTypeHolder> for ServiceWorker {
    /// <https://w3c.github.io/ServiceWorker/#service-worker-state-attribute>
    fn State(&self) -> ServiceWorkerState {
        self.state.get()
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-url-attribute>
    fn ScriptURL(&self) -> USVString {
        USVString(self.script_url.borrow().clone())
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-postmessage>
    fn PostMessage(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        transfer: CustomAutoRooterGuard<Vec<*mut JSObject>>,
    ) -> ErrorResult {
        self.post_message_impl(cx, message, transfer)
    }

    /// <https://w3c.github.io/ServiceWorker/#service-worker-postmessage>
    fn PostMessage_(
        &self,
        cx: &mut JSContext,
        message: HandleValue,
        options: &StructuredSerializeOptions,
    ) -> ErrorResult {
        auto_root!(&in(cx) let guard =
            options
                .transfer
                .iter()
                .map(|js| js.get())
                .collect::<Vec<_>>());
        self.post_message_impl(cx, message, guard)
    }

    // https://w3c.github.io/ServiceWorker/#service-worker-container-onerror-attribute
    event_handler!(error, GetOnerror, SetOnerror);

    // https://w3c.github.io/ServiceWorker/#ref-for-service-worker-onstatechange-attribute-1
    event_handler!(statechange, GetOnstatechange, SetOnstatechange);
}

impl TaskOnce for SimpleWorkerErrorHandler<ServiceWorker> {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn run_once(self, cx: &mut JSContext) {
        ServiceWorker::dispatch_simple_error(cx, self.addr);
    }
}
