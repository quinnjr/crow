/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::header::CACHE_CONTROL;
use http::{HeaderValue, Method, StatusCode};
use http_body_util::combinators::BoxBody;
use hyper::body::Incoming;
use hyper::{Request as HyperRequest, Response as HyperResponse};
use parking_lot::Mutex;
use satellite::base::id::TEST_PIPELINE_ID;
use satellite::config::prefs::Preferences;
use satellite::net::async_runtime::{self, spawn_task};
use satellite::net::http_cache::CacheKey;
use satellite::net::test_util::{make_body, make_server};
use satellite::net_traits::request::{CacheMode, Referrer, RequestBuilder};
use satellite::net_traits::response::ResponseBody;

use crate::{fetch_with_context, new_fetch_context_with_cache, set_preferences};

#[test]
fn simple_disk_restore() {
    let _runtime = async_runtime::init_async_runtime();
    let disk_cache_folder = tempfile::tempdir().unwrap();
    let disk_cache_path = disk_cache_folder.path().to_owned();

    let _preferences = set_preferences(Preferences {
        network_http_cache_size: 1,
        network_http_disk_cache_enabled: true,
        ..Default::default()
    });

    let mut fetch_context = new_fetch_context_with_cache(None, None, None, Some(disk_cache_path));
    assert!(fetch_context.state.http_cache.disk_cache().is_some());

    let mut key_to_bytes: HashMap<CacheKey, Vec<u8>> = HashMap::new();

    // Put 4 elements in the cache. As the memory size is 1, 3 should be evicted.
    for _i in 0..4 {
        let mut bytes = [0u8; 10];
        rand::fill(&mut bytes);
        let handler =
            move |_request: HyperRequest<Incoming>,
                  response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
                response
                    .headers_mut()
                    .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=36000"));
                *response.body_mut() = make_body(bytes.to_vec());
                *response.status_mut() = StatusCode::OK;
            };
        let (server, url) = make_server(handler);

        let request = RequestBuilder::new(None, url.clone(), Referrer::NoReferrer)
            .method(Method::GET)
            .cache_mode(CacheMode::ForceCache)
            .origin(url.origin())
            .pipeline_id(Some(TEST_PIPELINE_ID))
            .policy_container(Default::default())
            .build();

        key_to_bytes.insert(CacheKey::from_url(url.url()), bytes.to_vec());

        let _response = fetch_with_context(request, &mut fetch_context);
        server.close();
    }

    let disk_cache = fetch_context.state.http_cache.disk_cache();
    assert!(disk_cache.is_some());
    let disk_cache = disk_cache.unwrap();
    // The disk cache only holds hashes of its keys, so ask for each.
    let keys_on_disk = || -> Vec<CacheKey> {
        key_to_bytes
            .keys()
            .filter(|key| disk_cache.contains(key))
            .cloned()
            .collect()
    };

    // Preventing race as sending to disk cache is lazy
    let now = Instant::now();
    while Instant::now() < now + Duration::from_secs(3) {
        if keys_on_disk().len() == 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }

    let values_in_database = keys_on_disk();
    assert_eq!(values_in_database.len(), 3);
    let value1 = values_in_database[0].clone();
    let value2 = values_in_database[1].clone();

    let (sender1, receiver1) = crossbeam_channel::unbounded();
    let (sender2, receiver2) = crossbeam_channel::unbounded();

    let key_to_bytes = Arc::new(Mutex::new(key_to_bytes));

    let state = fetch_context.state.clone();
    let key_to_bytes_clone = key_to_bytes.clone();
    spawn_task(async move {
        let bytes = key_to_bytes_clone.lock().get(&value1).unwrap().to_owned();
        let mut value = state.http_cache.get_or_guard(value1).await;
        assert!(
            value.try_as_mut().is_some(),
            "Could not restore value that was sent to disk"
        );
        assert_eq!(
            *value.try_as_mut().unwrap().first().unwrap().body().lock(),
            ResponseBody::Done(bytes)
        );
        assert!(sender1.send(()).is_ok());
    });

    let state = fetch_context.state.clone();
    let key_to_bytes_clone = key_to_bytes.clone();
    spawn_task(async move {
        let bytes = key_to_bytes_clone.lock().get(&value2).unwrap().to_owned();
        let mut value = state.http_cache.get_or_guard(value2).await;
        assert!(
            value.try_as_mut().is_some(),
            "Could not restore value that was sent to disk"
        );
        assert_eq!(
            *value.try_as_mut().unwrap().first().unwrap().body().lock(),
            ResponseBody::Done(bytes)
        );
        assert!(sender2.send(()).is_ok());
    });

    receiver1
        .recv_deadline(Instant::now() + Duration::from_secs(2))
        .expect("Timeout");
    receiver2
        .recv_deadline(Instant::now() + Duration::from_secs(2))
        .expect("Timeout");
}
