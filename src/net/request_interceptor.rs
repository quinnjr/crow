/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use content_security_policy::Destination;
use embedder_traits::{GenericEmbedderProxy, WebResourceRequest, WebResourceResponseMsg};
use extensions::{ExtensionRegistry, RequestDetails, ResourceType, Verdict};
use log::{debug, error};
use net_traits::http_status::HttpStatus;
use net_traits::pub_domains::reg_suffix;
use net_traits::request::{Origin, Request, RequestMode};
use net_traits::response::{Response, ResponseBody};
use net_traits::{NetworkError, ResourceFetchTimingContainer};
use parking_lot::RwLock;
use servo_url::ServoUrl;

use crate::embedder::NetToEmbedderMsg;

#[derive(Clone)]
pub struct RequestInterceptor {
    embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>,
    /// Crow: the installed extensions, which may block or redirect requests.
    extensions: Arc<RwLock<ExtensionRegistry>>,
}

impl RequestInterceptor {
    pub fn new(embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>) -> RequestInterceptor {
        Self::with_extensions(embedder_proxy, Default::default())
    }

    /// An interceptor that also asks `extensions` about each request.
    pub fn with_extensions(
        embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>,
        extensions: Arc<RwLock<ExtensionRegistry>>,
    ) -> RequestInterceptor {
        RequestInterceptor {
            embedder_proxy,
            extensions,
        }
    }

    /// Crow: asks the installed extensions about `request`. Returns a
    /// network error if one blocks it. A redirect rewrites the request's
    /// current URL in place, as the upgrade to a potentially trustworthy URL
    /// does, rather than going through redirect handling.
    pub(crate) fn apply_extensions(&self, request: &mut Request) -> Option<Response> {
        let extensions = self.extensions.read();
        if extensions.is_empty() {
            return None;
        }
        let details = request_details(request);
        match extensions.evaluate(&details) {
            Verdict::Allow => None,
            Verdict::Block { by } => {
                debug!("Extension {by:?} blocked {}", details.url);
                Some(Response::network_error(NetworkError::ResourceLoadError(
                    "Blocked by an extension".into(),
                )))
            },
            Verdict::Redirect { to, by } => {
                debug!("Extension {by:?} redirected {} to {to}", details.url);
                *request.current_url_mut() = ServoUrl::from_url(to);
                None
            },
        }
    }

    pub(crate) async fn intercept_request(
        &self,
        request: &mut Request,
        response: &mut Option<Response>,
        timing_info: &ResourceFetchTimingContainer,
    ) {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let is_for_main_frame = matches!(request.destination, Destination::Document);
        let web_resource_request = WebResourceRequest {
            method: request.method.clone(),
            url: request.url(),
            headers: request.headers.clone(),
            destination: request.destination,
            referrer_url: request.referrer.to_url().cloned(),
            is_for_main_frame,
            is_redirect: request.redirect_count > 0,
        };

        self.embedder_proxy
            .send(NetToEmbedderMsg::WebResourceRequested(
                request.target_webview_id,
                web_resource_request,
                sender,
            ));

        // TODO: use done_chan and run in CoreResourceThreadPool.
        let mut accumulated_body = Vec::new();
        while let Some(message) = receiver.recv().await {
            match message {
                WebResourceResponseMsg::Start(webresource_response) => {
                    let timing = timing_info.inner().clone();
                    let mut response_override =
                        Response::new(webresource_response.url.into(), timing);
                    response_override.headers = webresource_response.headers;
                    response_override.status = HttpStatus::new(
                        webresource_response.status_code,
                        webresource_response.status_message,
                    );
                    *response = Some(response_override);
                },
                WebResourceResponseMsg::SendBodyData(data) => {
                    accumulated_body.push(data);
                },
                WebResourceResponseMsg::FinishLoad => {
                    if accumulated_body.is_empty() {
                        break;
                    }
                    let Some(response) = response.as_mut() else {
                        error!("Received unexpected FinishLoad message");
                        break;
                    };
                    *response.body.lock() =
                        ResponseBody::Done(accumulated_body.into_iter().flatten().collect());
                    break;
                },
                WebResourceResponseMsg::CancelLoad => {
                    *response = Some(Response::network_error(NetworkError::LoadCancelled));
                    break;
                },
                WebResourceResponseMsg::DoNotIntercept => break,
            }
        }
    }
}

/// The request as an extension sees it.
fn request_details(request: &Request) -> RequestDetails {
    let url = request.current_url().into_url();
    let initiator = match &request.origin {
        Origin::Origin(origin) if origin.is_tuple() => {
            url::Url::parse(&origin.ascii_serialization()).ok()
        },
        _ => None,
    };
    let is_third_party = initiator.as_ref().map(|initiator| {
        let site = |url: &url::Url| url.host_str().map(|host| reg_suffix(host).to_owned());
        site(initiator) != site(&url)
    });
    RequestDetails {
        url,
        method: request.method.as_str().to_owned(),
        resource_type: resource_type(request),
        initiator,
        is_third_party,
    }
}

/// <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest#type-ResourceType>
fn resource_type(request: &Request) -> ResourceType {
    if matches!(request.mode, RequestMode::WebSocket { .. }) {
        return ResourceType::Websocket;
    }
    match request.destination {
        Destination::Document => ResourceType::MainFrame,
        Destination::Frame | Destination::IFrame => ResourceType::SubFrame,
        Destination::Style | Destination::Xslt => ResourceType::Stylesheet,
        Destination::Script |
        Destination::Worker |
        Destination::SharedWorker |
        Destination::ServiceWorker |
        Destination::AudioWorklet |
        Destination::PaintWorklet => ResourceType::Script,
        Destination::Image => ResourceType::Image,
        Destination::Font => ResourceType::Font,
        Destination::Object | Destination::Embed => ResourceType::Object,
        Destination::Audio | Destination::Video | Destination::Track => ResourceType::Media,
        Destination::Report => ResourceType::CspReport,
        Destination::None | Destination::Json | Destination::Text => ResourceType::Xmlhttprequest,
        Destination::Manifest | Destination::WebIdentity => ResourceType::Other,
    }
}
