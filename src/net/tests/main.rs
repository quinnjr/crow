/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![cfg(test)]
#![expect(dead_code)]
// Dropping the last clone of a sender, a handle or a test server can close a
// channel or stop a thread, so the tests keep clones clippy calls redundant.
#![allow(clippy::redundant_clone)]

// The MallocSizeOf derive names `crate::malloc_size_of`.
use satellite::malloc_size_of;

mod cookie;
mod cookie_http_state;
mod cookie_jar_crypto;
mod data_loader;
mod decoder;
mod disk_cache;
mod extensions;
mod fetch;
#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
    ))
))]
mod secret_service;

fn fetch(request: Request, dc: Option<Sender<DevtoolsControlMsg>>) -> Response {
    fetch_with_context(request, &mut new_fetch_context(dc, None, None))
}
mod file_loader;
mod filemanager_thread;
mod hsts;
mod http_cache;
mod http_loader;
mod image_cache;
mod resource_thread;
mod subresource_integrity;
use std::path::PathBuf;
use std::sync::Arc;

use content_security_policy as csp;
use crossbeam_channel::{Receiver, Sender, unbounded};
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use satellite::devtools_traits::DevtoolsControlMsg;
use satellite::embedder_traits::{
    AuthenticationResponse, EmbedderMsg, EmbedderProxy, GenericEmbedderProxy,
};
use satellite::net::async_runtime::spawn_blocking_task;
use satellite::net::connector::{CACertificates, create_http_client, create_tls_config};
use satellite::net::embedder::NetToEmbedderMsg;
use satellite::net::fetch::cors_cache::CorsCache;
use satellite::net::fetch::methods::{self, BackpressureListener, FetchContext};
use satellite::net::filemanager_thread::FileManager;
use satellite::net::protocols::ProtocolRegistry;
use satellite::net::request_interceptor::RequestInterceptor;
use satellite::net::test::HttpState;
use satellite::net::test_util::{
    create_generic_embedder_proxy, make_body, make_server, make_ssl_server, replace_host_table,
};
use satellite::net_traits::FetchTaskTarget;
use satellite::net_traits::blob_url_store::BlobTokenCommunicator;
use satellite::net_traits::filemanager_thread::FileTokenCheck;
use satellite::net_traits::request::Request;
use satellite::net_traits::response::Response;
use satellite::url::{ImmutableOrigin, ServoUrl};
use tokio::sync::Mutex as TokioMutex;

const DEFAULT_USER_AGENT: &str = "Such Browser. Very Layout. Wow.";

/// Preferences that a test set, restored when this is dropped. The preferences are global,
/// and `cargo test` runs the tests on threads of one process, so the tests that change
/// them take turns through one lock, held until the preferences are restored. (nextest
/// runs each test in a process of its own.) Tests that only read the preferences don't take
/// the lock, so they can still see another test's preferences while it runs.
struct PreferencesGuard {
    previous: satellite::config::prefs::Preferences,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl Drop for PreferencesGuard {
    fn drop(&mut self) {
        satellite::config::prefs::set(self.previous.clone());
    }
}

/// Set the global preferences until the returned guard is dropped. Every test that changes
/// preferences must go through this.
fn set_preferences(preferences: satellite::config::prefs::Preferences) -> PreferencesGuard {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    // A test that panicked while holding the lock has still restored the preferences.
    let lock = LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let previous = satellite::config::prefs::get().clone();
    satellite::config::prefs::set(preferences);
    PreferencesGuard {
        previous,
        _lock: lock,
    }
}

struct FetchResponseCollector {
    sender: Option<tokio::sync::oneshot::Sender<Response>>,
}

fn create_embedder_proxy_and_receiver() -> (EmbedderProxy, Receiver<EmbedderMsg>) {
    create_generic_embedder_proxy_and_receiver::<EmbedderMsg>()
}

fn create_generic_embedder_proxy_and_receiver<T>() -> (GenericEmbedderProxy<T>, Receiver<T>) {
    let (sender, receiver) = unbounded();
    let event_loop_waker = || {
        struct DummyEventLoopWaker {}
        impl DummyEventLoopWaker {
            fn new() -> DummyEventLoopWaker {
                DummyEventLoopWaker {}
            }
        }
        impl satellite::embedder_traits::EventLoopWaker for DummyEventLoopWaker {
            fn wake(&self) {}
            fn clone_box(&self) -> Box<dyn satellite::embedder_traits::EventLoopWaker> {
                Box::new(DummyEventLoopWaker {})
            }
        }

        Box::new(DummyEventLoopWaker::new())
    };

    let embedder_proxy = satellite::embedder_traits::GenericEmbedderProxy {
        sender,
        event_loop_waker: event_loop_waker(),
    };

    (embedder_proxy, receiver)
}

fn receive_credential_prompt_msgs(
    embedder_receiver: Receiver<NetToEmbedderMsg>,
    response: Option<AuthenticationResponse>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        loop {
            let embedder_msg = embedder_receiver.recv().unwrap();
            match embedder_msg {
                NetToEmbedderMsg::RequestAuthentication(_, _, _, response_sender) => {
                    let _ = response_sender.send(response);
                    break;
                },
                NetToEmbedderMsg::WebResourceRequested(..) => {},
                _ => unreachable!(),
            }
        }
    })
}

fn create_http_state(
    fc: Option<GenericEmbedderProxy<NetToEmbedderMsg>>,
    disk_cache_path: Option<PathBuf>,
) -> HttpState {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let hsts_list = Arc::new(RwLock::new(satellite::net::hsts::HstsList::default()));
    let override_manager =
        satellite::net::connector::CertificateErrorOverrideManager::with_hsts_list(
            hsts_list.clone(),
        );
    let assignment = if let Some(disk_cache_path) = disk_cache_path {
        satellite::net::http_cache::HttpCacheAssignment::Public {
            cache_directory: disk_cache_path,
            is_persistent: false,
        }
    } else {
        satellite::net::http_cache::HttpCacheAssignment::Private
    };
    HttpState {
        hsts_list,
        cookie_jar: RwLock::new(satellite::net::cookie_storage::CookieStorage::new(150)),
        auth_cache: RwLock::new(satellite::net::resource_thread::AuthCache::default()),
        cors_cache: RwLock::new(satellite::net::fetch::cors_cache::CorsCache::default()),
        history_states: RwLock::new(FxHashMap::default()),
        http_cache: satellite::net::http_cache::HttpCache::new(assignment),
        client: create_http_client(create_tls_config(
            satellite::net::connector::CACertificates::Default,
            false, /* ignore_certificate_errors */
            override_manager.clone(),
        )),
        override_manager,
        embedder_proxy: fc.unwrap_or_else(create_generic_embedder_proxy),
    }
}

fn new_fetch_context(
    devtools_chan: Option<Sender<DevtoolsControlMsg>>,
    fc: Option<GenericEmbedderProxy<NetToEmbedderMsg>>,
    backpressure_listener: Option<BackpressureListener>,
) -> FetchContext {
    new_fetch_context_with_cache(devtools_chan, fc, backpressure_listener, None)
}

fn new_fetch_context_with_cache(
    devtools_chan: Option<Sender<DevtoolsControlMsg>>,
    fc: Option<GenericEmbedderProxy<NetToEmbedderMsg>>,
    backpressure_listener: Option<BackpressureListener>,
    disk_cache_path: Option<PathBuf>,
) -> FetchContext {
    let sender = fc.unwrap_or_else(create_generic_embedder_proxy);

    FetchContext {
        state: Arc::new(create_http_state(Some(sender.clone()), disk_cache_path)),
        user_agent: DEFAULT_USER_AGENT.into(),
        devtools_chan,
        filemanager: FileManager::new(sender.clone(), BlobTokenCommunicator::stub_for_testing()),
        file_token: FileTokenCheck::NotRequired,
        request_interceptor: Arc::new(TokioMutex::new(RequestInterceptor::new(sender))),
        cancellation_listener: Arc::new(Default::default()),
        backpressure_listener,
        protocols: Arc::new(ProtocolRegistry::with_internal_protocols()),
        websocket_chan: None,
        ca_certificates: CACertificates::Default,
        ignore_certificate_errors: false,
        preloaded_resources: Default::default(),
        in_flight_keep_alive_records: Default::default(),
    }
}
impl FetchTaskTarget for FetchResponseCollector {
    fn process_request_body(&mut self, _: &Request) {}
    fn process_response(&mut self, _: &Request, _: &Response) {}
    fn process_response_chunk(&mut self, _: &Request, _: bytes::Bytes) {}
    /// Fired when the response is fully fetched
    fn process_response_eof(&mut self, _: &Request, response: &Response) {
        let _ = self.sender.take().unwrap().send(response.clone());
    }
    fn process_csp_violations(&mut self, _: &Request, _: Vec<csp::Violation>) {}

    fn process_response_length_hint(&mut self, _: &Request, _: usize) {}
}

fn fetch_with_context(request: Request, context: &mut FetchContext) -> Response {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut target = FetchResponseCollector {
        sender: Some(sender),
    };
    spawn_blocking_task(async move {
        methods::fetch(request, &mut target, context).await;
        receiver.await.unwrap()
    })
}

fn fetch_with_cors_cache(request: Request, cache: &mut CorsCache) -> Response {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut target = FetchResponseCollector {
        sender: Some(sender),
    };
    let fetch_context = new_fetch_context(None, None, None);
    // Pre-seed the shared CORS cache in the context, then read it back after.
    *fetch_context.state.cors_cache.write() = cache.clone();
    let (response, new_cors_cache) = spawn_blocking_task(async move {
        methods::fetch(request, &mut target, &fetch_context).await;
        (
            receiver.await.unwrap(),
            fetch_context.state.cors_cache.read().clone(),
        )
    });
    *cache = new_cors_cache;
    response
}

pub(crate) fn mock_origin() -> ImmutableOrigin {
    ServoUrl::parse("http://servo.org").unwrap().origin()
}
