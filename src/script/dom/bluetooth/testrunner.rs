/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::base::generic_channel::GenericSender;
use crate::bluetooth_traits::BluetoothRequest;
use crate::profile_traits::generic_channel;
use crate::script::conversions::Convert;
use crate::script::dom::bindings::codegen::Bindings::TestRunnerBinding::TestRunnerMethods;
use crate::script::dom::bindings::error::ErrorResult;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

// https://webbluetoothcg.github.io/web-bluetooth/tests#test-runner
#[dom_struct]
pub(crate) struct TestRunner {
    reflector_: Reflector,
}

impl TestRunner {
    pub(crate) fn new_inherited() -> TestRunner {
        TestRunner {
            reflector_: Reflector::new(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<TestRunner> {
        reflect_dom_object(cx, Box::new(TestRunner::new_inherited()), global)
    }

    fn get_bluetooth_thread(&self) -> GenericSender<BluetoothRequest> {
        self.global().as_window().bluetooth_thread()
    }
}

impl TestRunnerMethods<crate::script::DomTypeHolder> for TestRunner {
    // https://webbluetoothcg.github.io/web-bluetooth/tests#setBluetoothMockDataSet
    #[expect(non_snake_case)]
    fn SetBluetoothMockDataSet(&self, dataSetName: DOMString) -> ErrorResult {
        let (sender, receiver) =
            generic_channel::channel(self.global().time_profiler_chan().clone()).unwrap();
        self.get_bluetooth_thread()
            .send(BluetoothRequest::Test(String::from(dataSetName), sender))
            .unwrap();
        match receiver.recv().unwrap() {
            Ok(()) => Ok(()),
            Err(error) => Err(error.convert()),
        }
    }
}
