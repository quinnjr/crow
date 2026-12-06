/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::base::id::PipelineId;
use crate::constellation_traits::StructuredSerializedData;
use crate::script::dom::bindings::refcounted::Trusted;
use crate::script::messaging::CommonScriptMsg;
use crate::script_bindings::reflector::DomObject;
use crate::url::ImmutableOrigin;

/// Messages used to control the worker event loops
#[derive(MallocSizeOf)]
pub(crate) enum WorkerScriptMsg {
    /// Common variants associated with the script messages
    Common(CommonScriptMsg),
    /// Message sent through Worker.postMessage
    DOMMessage(MessageData),
}

#[derive(MallocSizeOf)]
pub(crate) struct MessageData {
    pub origin: ImmutableOrigin,
    pub data: Box<StructuredSerializedData>,
    pub pipeline_id: PipelineId,
}

pub(crate) struct SimpleWorkerErrorHandler<T: DomObject> {
    pub(crate) addr: Trusted<T>,
}

impl<T: DomObject> SimpleWorkerErrorHandler<T> {
    pub(crate) fn new(addr: Trusted<T>) -> SimpleWorkerErrorHandler<T> {
        SimpleWorkerErrorHandler { addr }
    }
}
