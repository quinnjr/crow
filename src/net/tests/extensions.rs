/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fetches that installed extensions block or redirect.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use extensions::dnr::Ruleset;
use extensions::manifest::Manifest;
use extensions::web_request::{BlockingResponse, RequestFilter};
use extensions::{ExtensionRegistry, RequestDetails};
use http::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use parking_lot::RwLock;
use satellite::base::id::TEST_WEBVIEW_ID;
use satellite::net::request_interceptor::RequestInterceptor;
use satellite::net_traits::NetworkError;
use satellite::net_traits::blob_url_store::UrlWithBlobClaim;
use satellite::net_traits::request::{RedirectMode, Referrer, RequestBuilder};
use satellite::net_traits::response::{Response, ResponseBody, ResponseType};
use tokio::sync::Mutex as TokioMutex;

use crate::{
    create_generic_embedder_proxy, fetch_with_context, make_body, make_server, new_fetch_context,
};

const MANIFEST: &str = r#"{
    "manifest_version": 3,
    "name": "Blocker",
    "version": "1",
    "permissions": ["declarativeNetRequest", "webRequest", "webRequestBlocking"],
    "host_permissions": ["<all_urls>"],
    "declarative_net_request": {
        "rule_resources": [{ "id": "default", "enabled": true, "path": "rules.json" }]
    }
}"#;

/// Fetches `path` from a server that answers with the path it was asked
/// for, with `registry` installed. Returns the response and the number of
/// requests the server saw.
fn fetch_with_extensions(registry: ExtensionRegistry, path: &str) -> (Response, usize) {
    fetch_with_extensions_and_mode(registry, path, RedirectMode::Follow, false)
}

/// [`fetch_with_extensions`], with the request's redirect mode, and with an
/// `Authorization` header if `authorization`. The server adds `+auth` to its
/// answer when the header reaches it.
fn fetch_with_extensions_and_mode(
    registry: ExtensionRegistry,
    path: &str,
    redirect_mode: RedirectMode,
    authorization: bool,
) -> (Response, usize) {
    let hits = Arc::new(AtomicUsize::new(0));
    let server_hits = hits.clone();
    let handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            server_hits.fetch_add(1, Ordering::SeqCst);
            let mut answer = request.uri().path().to_owned();
            if request.headers().contains_key(AUTHORIZATION) {
                answer.push_str("+auth");
            }
            *response.body_mut() = make_body(answer.into_bytes());
        };
    let (server, base) = make_server(handler);
    let url = UrlWithBlobClaim::new(base.url().join(path).unwrap(), None);

    let mut context = new_fetch_context(None, None, None);
    context.request_interceptor = Arc::new(TokioMutex::new(RequestInterceptor::with_extensions(
        create_generic_embedder_proxy(),
        Arc::new(RwLock::new(registry)),
    )));
    let mut headers = HeaderMap::new();
    if authorization {
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer secret"));
    }
    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .headers(headers)
        .redirect_mode(redirect_mode)
        .policy_container(Default::default())
        .build();
    let response = fetch_with_context(request, &mut context);
    server.close();
    (response, hits.load(Ordering::SeqCst))
}

fn body(response: &Response) -> Vec<u8> {
    match *response.body.lock() {
        ResponseBody::Done(ref body) => body.clone(),
        _ => panic!("response body is not complete"),
    }
}

#[test]
fn test_fetch_blocked_by_extension_rule_never_reaches_the_server() {
    let mut registry = ExtensionRegistry::default();
    let rules = Ruleset::parse(
        r#"[{"id":1,"action":{"type":"block"},
             "condition":{"urlFilter":"/ads/","resourceTypes":["xmlhttprequest"]}}]"#,
    )
    .unwrap();
    registry
        .install(
            Manifest::parse(MANIFEST).unwrap(),
            vec![("default".into(), rules)],
        )
        .unwrap();

    let (response, hits) = fetch_with_extensions(registry, "/ads/banner.js");

    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::ResourceLoadError(
            "Blocked by an extension".into()
        ))
    );
    assert_eq!(hits, 0);
}

#[test]
fn test_fetch_redirected_by_blocking_listener() {
    let mut registry = ExtensionRegistry::default();
    let id = registry
        .install(Manifest::parse(MANIFEST).unwrap(), Vec::new())
        .unwrap();
    registry
        .add_blocking_listener(
            id,
            RequestFilter::new(&["<all_urls>"], None).unwrap(),
            Arc::new(|details: &RequestDetails| {
                if details.url.path() == "/heavy.js" {
                    let mut light = details.url.clone();
                    light.set_path("/light.js");
                    BlockingResponse::Redirect(light)
                } else {
                    BlockingResponse::Continue
                }
            }),
        )
        .unwrap();

    let (response, hits) = fetch_with_extensions(registry, "/heavy.js");

    assert!(!response.is_network_error());
    assert_eq!(body(&response), b"/light.js");
    assert_eq!(hits, 1);
}

#[test]
fn test_fetch_with_no_matching_rule_is_untouched() {
    let mut registry = ExtensionRegistry::default();
    let rules =
        Ruleset::parse(r#"[{"id":1,"action":{"type":"block"},"condition":{"urlFilter":"/ads/"}}]"#)
            .unwrap();
    registry
        .install(
            Manifest::parse(MANIFEST).unwrap(),
            vec![("default".into(), rules)],
        )
        .unwrap();

    let (response, hits) = fetch_with_extensions(registry, "/app.js");

    assert_eq!(body(&response), b"/app.js");
    assert_eq!(hits, 1);
}

/// A registry with one extension whose rule sends `/heavy.js` to
/// `/light.js`, keeping the rest of the URL.
fn heavy_to_light() -> ExtensionRegistry {
    with_rules(
        r#"[{"id":1,"action":{"type":"redirect","redirect":{"regexSubstitution":"/light.js"}},
             "condition":{"regexFilter":"/heavy\\.js"}}]"#,
    )
}

/// A registry with one extension with the ruleset `json`.
fn with_rules(json: &str) -> ExtensionRegistry {
    let mut registry = ExtensionRegistry::default();
    let rules = Ruleset::parse(json).unwrap();
    registry
        .install(
            Manifest::parse(MANIFEST).unwrap(),
            vec![("default".into(), rules)],
        )
        .unwrap();
    registry
}

#[test]
fn test_fetch_redirected_by_extension_rule() {
    let (response, hits) = fetch_with_extensions(heavy_to_light(), "/heavy.js");

    assert!(!response.is_network_error());
    assert_eq!(body(&response), b"/light.js");
    assert!(
        response
            .actual_response()
            .url()
            .unwrap()
            .as_str()
            .ends_with("/light.js")
    );
    assert_eq!(hits, 1);
}

#[test]
fn test_fetch_with_redirect_mode_error_fails_on_extension_redirect() {
    let (response, hits) =
        fetch_with_extensions_and_mode(heavy_to_light(), "/heavy.js", RedirectMode::Error, false);

    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::RedirectError)
    );
    assert_eq!(hits, 0);
}

#[test]
fn test_fetch_redirect_target_is_checked_by_extensions_too() {
    let registry = with_rules(
        r#"[{"id":1,"action":{"type":"redirect","redirect":{"regexSubstitution":"/light.js"}},
             "condition":{"regexFilter":"/heavy\\.js"}},
            {"id":2,"action":{"type":"block"},"condition":{"urlFilter":"/light.js"}}]"#,
    );
    let (response, hits) = fetch_with_extensions(registry, "/heavy.js");

    assert!(response.is_network_error());
    assert_eq!(hits, 0);
}

#[test]
fn test_fetch_keeps_authorization_on_same_origin_extension_redirect() {
    let (response, _) =
        fetch_with_extensions_and_mode(heavy_to_light(), "/heavy.js", RedirectMode::Follow, true);

    assert_eq!(body(&response), b"/light.js+auth");
}

#[test]
fn test_fetch_drops_authorization_on_cross_origin_extension_redirect() {
    // localhost and 127.0.0.1 are the same server but different origins.
    let registry = with_rules(
        r#"[{"id":1,"action":{"type":"redirect","redirect":{
                "regexSubstitution":"http://127.0.0.1:\\1/light.js"}},
             "condition":{"regexFilter":"^http://localhost:(\\d+)/heavy\\.js"}}]"#,
    );
    let (response, hits) =
        fetch_with_extensions_and_mode(registry, "/heavy.js", RedirectMode::Follow, true);

    // The response is now cross-origin, so filtered: read what the server
    // sent from the internal response.
    assert!(!response.is_network_error());
    assert_eq!(body(response.actual_response()), b"/light.js");
    assert_eq!(hits, 1);
}

#[test]
fn test_fetch_with_redirect_mode_manual_gets_opaque_redirect_from_extension() {
    let (response, hits) =
        fetch_with_extensions_and_mode(heavy_to_light(), "/heavy.js", RedirectMode::Manual, false);

    assert_eq!(response.response_type, ResponseType::OpaqueRedirect);
    assert_eq!(hits, 0);
}
