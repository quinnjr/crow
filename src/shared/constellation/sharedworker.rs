/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::Arc;

use content_security_policy::Violation;
use serde::{Deserialize, Serialize};

use crate::base::generic_channel::{GenericCallback, GenericReceiver, GenericSender};
use crate::base::id::{
    BrowsingContextId, MessagePortId, PipelineId, PipelineNamespaceRequest, WebViewId,
};
use crate::config::prefs::PrefValue;
use crate::constellation_traits::{MessagePortImpl, WorkerGlobalScopeInit};
use crate::fonts_traits::SystemFontServiceProxySender;
use crate::net_traits::ResourceThreads;
use crate::net_traits::blob_url_store::TransferableUrlWithBlobClaim;
use crate::net_traits::policy_container::PolicyContainer;
use crate::net_traits::pub_domains::Site;
use crate::net_traits::request::{CredentialsMode, InsecureRequestsPolicy, Referrer};
use crate::paint_api::CrossProcessPaintApi;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SharedWorkerType {
    Classic,
    Module,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SharedWorkerOptions {
    pub name: String,
    pub worker_type: SharedWorkerType,
    pub credentials: CredentialsMode,
    pub extended_lifetime: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SharedWorkerCreationData {
    pub init: WorkerGlobalScopeInit,
    pub webview_id: WebViewId,
    pub browsing_context_id: BrowsingContextId,
    pub top_level_site: Option<Site>,
    pub options: SharedWorkerOptions,
    pub url: TransferableUrlWithBlobClaim,
    pub referrer: Referrer,
    pub policy_container: Arc<PolicyContainer>,
    pub insecure_requests_policy: InsecureRequestsPolicy,
    pub has_trustworthy_ancestor_origin: bool,
    pub is_nested_browsing_context: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SharedWorkerConnect {
    pub connection_id: MessagePortId,
    pub creation: SharedWorkerCreationData,
    pub port: MessagePortImpl,
    pub reply: GenericCallback<SharedWorkerClientMessage>,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum SharedWorkerClientMessage {
    Connected { enable_port: bool },
    Error,
    CspViolations(Vec<Violation>),
}

#[derive(Debug, Deserialize, Serialize)]
pub enum SharedWorkerManagerMessage {
    Connect(Box<SharedWorkerConnect>),
    UpdateOwners {
        fully_active: HashMap<PipelineId, bool>,
        has_loading_document: bool,
    },
    RemoveOwner(PipelineId),
    SetNetworkOnlineState(bool),
    /// Preferences were updated in the parent process.
    PreferencesUpdated(Vec<(String, PrefValue)>),
    Exit,
}

#[derive(Deserialize, Serialize)]
pub struct SharedWorkerManagerSenders {
    pub resource_threads: ResourceThreads,
    pub paint_api: CrossProcessPaintApi,
    pub system_font_service_sender: SystemFontServiceProxySender,
    pub receiver: GenericReceiver<SharedWorkerManagerMessage>,
    pub namespace_request_sender: GenericSender<PipelineNamespaceRequest>,
    pub lifeline: GenericCallback<()>,
}
