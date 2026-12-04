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
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::request_interceptor::RequestInterceptor;
use net_traits::NetworkError;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::response::{Response, ResponseBody};
use parking_lot::RwLock;
use servo_base::id::TEST_WEBVIEW_ID;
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
    let hits = Arc::new(AtomicUsize::new(0));
    let server_hits = hits.clone();
    let handler =
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            server_hits.fetch_add(1, Ordering::SeqCst);
            *response.body_mut() = make_body(request.uri().path().as_bytes().to_vec());
        };
    let (server, base) = make_server(handler);
    let url = UrlWithBlobClaim::new(base.url().join(path).unwrap(), None);

    let mut context = new_fetch_context(None, None);
    context.request_interceptor = Arc::new(TokioMutex::new(RequestInterceptor::with_extensions(
        create_generic_embedder_proxy(),
        Arc::new(RwLock::new(registry)),
    )));
    let request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url.clone(), Referrer::NoReferrer)
        .origin(url.origin())
        .policy_container(Default::default())
        .build();
    let response = fetch_with_context(request, &mut context);
    let _ = server.close();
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
