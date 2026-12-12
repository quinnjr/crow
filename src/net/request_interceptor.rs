/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use content_security_policy::Destination;
use extensions::request::is_extension_visible_scheme;
use extensions::{ExtensionRegistry, RequestDetails, ResourceType, Verdict};
use http::StatusCode;
use http::header::AUTHORIZATION;
use log::{debug, error};
use parking_lot::RwLock;

use crate::embedder_traits::{GenericEmbedderProxy, WebResourceRequest, WebResourceResponseMsg};
use crate::net::embedder::NetToEmbedderMsg;
use crate::net_traits::blob_url_store::UrlWithBlobClaim;
use crate::net_traits::http_status::HttpStatus;
use crate::net_traits::pub_domains::reg_suffix;
use crate::net_traits::request::{InternalRequest, Origin, RedirectMode, Request, RequestMode};
use crate::net_traits::response::{Response, ResponseBody, ResponseType};
use crate::net_traits::{NetworkError, ResourceFetchTiming, ResourceFetchTimingContainer};
use crate::url::ServoUrl;

#[derive(Clone)]
pub struct RequestInterceptor {
    embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>,
    /// Satellite: the installed extensions, which may block or redirect requests.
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

    /// Satellite: the installed extensions.
    pub(crate) fn extensions(&self) -> Arc<RwLock<ExtensionRegistry>> {
        self.extensions.clone()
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

/// The most redirects a request may go through, as in Fetch.
const MAX_REDIRECTS: u32 = 20;

/// Satellite: asks the installed extensions about `request`, before Fetch's
/// checks run, so they apply to wherever an extension sends it. Returns a
/// network error if an extension blocks the request.
///
/// A redirect is internal, as in Chrome: the target is added to the
/// request's URL list and counts towards the redirect limit, the
/// `Authorization` header is dropped if the origin changes, as for an HTTP
/// redirect, and the extensions are asked again about the target. A request
/// whose redirect mode is `error` fails. Only `http`, `https`, `ws` and
/// `wss` requests are seen, and the registry allows redirects only to those
/// schemes.
///
/// WebSocket requests may be blocked but not redirected yet: the WebSocket
/// loader connects to the request's first URL, so a redirect is ignored.
///
/// Satellite's own requests, such as downloads from the Chrome Web Store, are
/// internal and not seen, as in Chrome.
///
/// The registry lock is held only while the rules are applied. Blocking
/// listeners run after it is released, on a blocking thread, since they
/// may be slow.
pub(crate) async fn apply_extensions(
    extensions: &RwLock<ExtensionRegistry>,
    request: &mut Request,
) -> Option<Response> {
    if request.is_internal_request == InternalRequest::Yes {
        return None;
    }
    loop {
        let details = request_details(request)?;
        let pending = {
            let registry = extensions.read();
            if registry.is_empty() {
                return None;
            }
            registry.begin(&details)
        };
        let url = details.url.clone();
        let verdict = if pending.has_listeners() {
            match tokio::task::spawn_blocking(move || pending.finish(&details)).await {
                Ok(verdict) => verdict,
                // A listener panicked: fail closed.
                Err(_) => {
                    return Some(Response::network_error(NetworkError::ResourceLoadError(
                        "An extension failed".into(),
                    )));
                },
            }
        } else {
            pending.finish(&details)
        };
        match verdict {
            Verdict::Allow => return None,
            Verdict::Block { by } => {
                debug!("Extension {by:?} blocked {url}");
                return Some(Response::network_error(NetworkError::ResourceLoadError(
                    "Blocked by an extension".into(),
                )));
            },
            Verdict::Redirect { by, .. }
                if matches!(request.mode, RequestMode::WebSocket { .. }) =>
            {
                debug!("Ignoring extension {by:?}'s redirect of WebSocket {url}");
                return None;
            },
            Verdict::Redirect { to, by } => {
                debug!("Extension {by:?} redirected {url} to {to}");
                if request.redirect_mode == RedirectMode::Error {
                    return Some(Response::network_error(NetworkError::RedirectError));
                }
                if request.redirect_count >= MAX_REDIRECTS {
                    return Some(Response::network_error(NetworkError::TooManyRedirects));
                }
                let to = ServoUrl::from_url(to);
                // A request that handles its own redirects, such as
                // `fetch(url, {redirect: "manual"})`, gets an opaque redirect,
                // as for an HTTP 307. Navigations follow it.
                if request.redirect_mode == RedirectMode::Manual &&
                    request.mode != RequestMode::Navigate
                {
                    let mut redirect = Response::new(
                        request.current_url(),
                        ResourceFetchTiming::new(request.timing_type()),
                    );
                    redirect.status = StatusCode::TEMPORARY_REDIRECT.into();
                    redirect.location_url = Some(Ok(to));
                    *redirect.body.lock() = ResponseBody::Done(Vec::new());
                    return Some(redirect.to_filtered(ResponseType::OpaqueRedirect));
                }
                if to.origin() != request.current_url().origin() {
                    request.headers.remove(AUTHORIZATION);
                }
                request.redirect_count += 1;
                request
                    .url_list
                    .push(UrlWithBlobClaim::from_url_without_having_claimed_blob(to));
            },
        }
    }
}

/// The request as an extension sees it, or `None` if extensions do not see
/// it. A WebSocket request's URL is `http` or `https` by the time it is
/// fetched; extensions see its `ws` or `wss` URL.
fn request_details(request: &Request) -> Option<RequestDetails> {
    let mut url = request.current_url().into_url();
    if matches!(request.mode, RequestMode::WebSocket { .. }) {
        let scheme = match url.scheme() {
            "http" => "ws",
            "https" => "wss",
            _ => return None,
        };
        url.set_scheme(scheme).ok()?;
    }
    if !is_extension_visible_scheme(url.scheme()) {
        return None;
    }
    let initiator = match &request.origin {
        Origin::Origin(origin) if origin.is_tuple() => {
            url::Url::parse(&origin.ascii_serialization()).ok()
        },
        _ => None,
    };
    let is_third_party = match &request.origin {
        // A navigation the user started, from the address bar, has an
        // opaque origin but no initiator: it is not third-party.
        Origin::Origin(origin) if !origin.is_tuple() => {
            let top_level_navigation = matches!(request.destination, Destination::Document) &&
                !request
                    .client
                    .as_ref()
                    .is_some_and(|client| client.is_nested_browsing_context);
            // Anything else from an opaque origin, such as a sandboxed
            // frame, is third-party to everything.
            (!top_level_navigation).then_some(true)
        },
        _ => initiator
            .as_ref()
            .map(|initiator| site(initiator) != site(&url)),
    };
    Some(RequestDetails {
        url,
        method: request.method.as_str().to_owned(),
        resource_type: resource_type(request),
        initiator,
        is_third_party,
    })
}

/// The site of `url`: its registrable domain, or its host if that is an IP
/// address.
fn site(url: &url::Url) -> Option<String> {
    match url.host()? {
        url::Host::Domain(domain) => Some(reg_suffix(domain).to_owned()),
        host => Some(host.to_string()),
    }
}

/// <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest#type-ResourceType>
fn resource_type(request: &Request) -> ResourceType {
    if matches!(request.mode, RequestMode::WebSocket { .. }) {
        return ResourceType::Websocket;
    }
    match request.destination {
        // A navigation's client says whether the browsing context it loads
        // into is nested: an iframe that navigates itself is a sub frame.
        Destination::Document
            if request
                .client
                .as_ref()
                .is_some_and(|client| client.is_nested_browsing_context) =>
        {
            ResourceType::SubFrame
        },
        Destination::Document => ResourceType::MainFrame,
        // `navigator.sendBeacon()` requests. A `fetch()` with `keepalive` is
        // an `xmlhttprequest`, as in Chrome.
        Destination::None if request.beacon => ResourceType::Ping,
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
