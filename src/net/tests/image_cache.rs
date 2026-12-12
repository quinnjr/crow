/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
// For dummy Font Resolver
use satellite::base::id::{PipelineId, TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use satellite::embedder_traits::resources::ResourceBytes;
use satellite::net::image_cache::ImageCacheFactoryImpl;
use satellite::net_traits::image_cache::{
    FontResolver, ImageCache, ImageCacheFactory, ImageCacheResponseMessage, ImageCacheResult,
    ImageLoadListener, ImageOrMetadataAvailable, ImageResponse, PendingImageId,
    PendingImageResponse, RasterizationResult, SvgFontFace, SvgFontRequest,
};
use satellite::net_traits::request::RequestId;
use satellite::net_traits::{
    FetchMetadata, FetchResponseMsg, FilteredMetadata, Metadata, NetworkError, ResourceFetchTiming,
    ResourceTimingType,
};
use satellite::paint_api::{CrossProcessPaintApi, PaintMessage};
use satellite::pixels::{ImageMetadata, PixelFormat, RasterImage};
use satellite::url::ServoUrl;
use satellite_macros::MallocSizeOf;
use uuid::Uuid;
use webrender_api::ImageKey;

use crate::mock_origin;

#[derive(MallocSizeOf)]
struct DummyFontResolver;

impl FontResolver for DummyFontResolver {
    fn resolve(&self, _: &SvgFontRequest) -> Option<SvgFontFace> {
        None
    }
}

/// Resolves every request to the same test font and counts the requests.
#[derive(Default, MallocSizeOf)]
struct OneFontResolver {
    #[ignore_malloc_size_of = "Only a counter"]
    requests: AtomicUsize,
}

const TEST_FONT: &[u8] = include_bytes!("../../fonts/tests/support/CSSTest/csstest-ascii.ttf");

impl FontResolver for OneFontResolver {
    fn resolve(&self, _: &SvgFontRequest) -> Option<SvgFontFace> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        Some(SvgFontFace {
            data: Arc::new(TEST_FONT),
            index: 0,
        })
    }
}

fn create_test_image_cache() -> (Arc<dyn ImageCache>, Receiver<PipelineId>) {
    create_test_image_cache_with_fonts(Arc::new(DummyFontResolver))
}

fn create_test_image_cache_with_fonts(
    font_resolver: Arc<dyn FontResolver>,
) -> (Arc<dyn ImageCache>, Receiver<PipelineId>) {
    let (sender, receiver) = unbounded();
    let paint_api = CrossProcessPaintApi::dummy_with_callback(Some(Box::new(move |msg| {
        if let PaintMessage::GenerateImageKeysForPipeline(_, pipeline_id) = msg {
            let _ = sender.send(pipeline_id);
        }
    })));
    let factory = ImageCacheFactoryImpl::new(ResourceBytes::from_vec(vec![]));
    let cache = factory.create(TEST_WEBVIEW_ID, TEST_PIPELINE_ID, &paint_api, font_resolver);
    (cache, receiver)
}

fn handle_pending_key_requests(cache: &Arc<dyn ImageCache>, receiver: &Receiver<PipelineId>) {
    while let Ok(_pipeline_id) = receiver.try_recv() {
        let keys: Vec<_> = (0..10)
            .map(|i| ImageKey::new(webrender_api::IdNamespace(42), i as u32))
            .collect();
        cache.dispatch_fill_key_cache_with_batch_of_keys(keys);
    }
}

fn create_test_listener(id: PendingImageId, sender: Sender<ImageResponse>) -> ImageLoadListener {
    let callback = Box::new(move |msg: ImageCacheResponseMessage| {
        if let ImageCacheResponseMessage::NotifyPendingImageLoadStatus(PendingImageResponse {
            response,
            ..
        }) = msg
        {
            let _ = sender.send(response);
        }
    });
    ImageLoadListener::new(callback, TEST_PIPELINE_ID, id)
}

fn jpeg_image_bytes() -> Vec<u8> {
    include_bytes!("test.jpeg").to_vec()
}

fn svg_image_bytes() -> Vec<u8> {
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
    <circle cx="50" cy="50" r="40" fill="red"/>
</svg>"#
        .to_vec()
}

fn create_test_metadata(mime_type: Option<mime::Mime>) -> FetchMetadata {
    let url = ServoUrl::parse("http://example.com").unwrap();
    let mut metadata = Metadata::default(url);
    metadata.set_content_type(mime_type.as_ref());
    FetchMetadata::Filtered {
        filtered: FilteredMetadata::Opaque,
        unsafe_: metadata,
    }
}

fn create_request_id() -> RequestId {
    RequestId(Uuid::nil())
}

fn create_timing() -> ResourceFetchTiming {
    ResourceFetchTiming::new(ResourceTimingType::Resource)
}

#[test]
fn test_get_cached_image_status_before_request() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::ReadyForRequest(id) => {
            assert!(id.0 > 0);
        },
        _ => panic!("Expected ReadyForRequest"),
    }
}

#[test]
fn test_get_cached_image_status_no_response_data() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending after initial request"),
    }
}

#[test]
fn test_notify_pending_response_with_headers() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending after headers received"),
    }
}

#[test]
fn test_notify_pending_response_with_partial_chunk() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let small_chunk = vec![0u8; 10];
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), small_chunk.into()),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending with insufficient data"),
    }
}

#[test]
fn test_notify_pending_response_with_metadata_chunk() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    let metadata_chunk = jpeg_bytes[..200.min(jpeg_bytes.len())].to_vec();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), metadata_chunk.into()),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Available(ImageOrMetadataAvailable::MetadataAvailable(metadata, _)) => {
            assert!(metadata.width > 0);
            assert!(metadata.height > 0);
        },
        ImageCacheResult::Pending(_) => {},
        _ => panic!("Expected MetadataAvailable or Pending"),
    }
}

#[test]
fn test_notify_pending_response_complete() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        if matches!(
            result,
            ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { .. })
        ) {
            break;
        }
    }

    let image = cache.get_image(url, origin, None);
    assert!(image.is_some());
    assert!(image.unwrap().as_raster_image().is_some());
}

#[test]
fn test_notify_pending_response_network_error() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Err(NetworkError::InvalidMethod)),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(
            create_request_id(),
            Err(NetworkError::InvalidMethod),
            create_timing(),
        ),
    );

    let result = cache.get_cached_image_status(url, &origin, None);
    assert!(matches!(result, ImageCacheResult::FailedToLoadOrDecode));
}

#[test]
fn test_image_listener_on_complete_response() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        if let Ok(ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..)) =
            receiver.recv_timeout(Duration::from_millis(10))
        {
            break;
        }
    }
}

#[test]
fn test_image_listener_on_network_error() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Err(NetworkError::InvalidMethod)),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(
            create_request_id(),
            Err(NetworkError::InvalidMethod),
            create_timing(),
        ),
    );

    match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
        Ok(ImageResponse::FailedToLoadOrDecode) => {},
        Ok(_) => panic!("Expected FailedToLoadOrDecode response"),
        Err(_) => panic!("Expected to receive error response"),
    }
}

#[test]
fn test_image_listener_on_metadata_available() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    let metadata_chunk = jpeg_bytes[..200.min(jpeg_bytes.len())].to_vec();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), metadata_chunk.into()),
    );

    match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
        Ok(ImageResponse::MetadataLoaded(metadata)) => {
            assert!(metadata.width > 0);
            assert!(metadata.height > 0);
        },
        Ok(_) => {},
        Err(_) => {},
    }
}

#[test]
fn test_get_image_returns_none_when_not_loaded() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let image = cache.get_image(url, origin, None);
    assert!(image.is_none());
}

#[test]
fn test_multiple_listeners_same_image() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender1, receiver1) = unbounded();
    let listener1 = create_test_listener(id, sender1);

    let (sender2, receiver2) = unbounded();
    let listener2 = create_test_listener(id, sender2);

    cache.add_listener(listener1);
    cache.add_listener(listener2);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match receiver1.recv_timeout(Duration::from_millis(10)) {
            Ok(ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..)) => break,
            Ok(_) => {},
            Err(_) => {},
        }
    }

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match receiver2.recv_timeout(Duration::from_millis(10)) {
            Ok(ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..)) => break,
            Ok(_) => {},
            Err(_) => {},
        }
    }
}

#[test]
fn test_cached_image_reuse() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        if matches!(result, ImageCacheResult::Available(_)) {
            break;
        }
    }
}

#[test]
fn test_svg_rasterization() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let satellite::net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    cache.rasterize_vector_image(vec_img.id, size, None);
}

#[test]
fn test_rasterization_listener() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let satellite::net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let notified = Arc::new(AtomicBool::new(false));
    let notified_clone = notified.clone();

    let callback = Box::new(move |msg: ImageCacheResponseMessage| {
        if let ImageCacheResponseMessage::VectorImageRasterizationComplete(_) = msg {
            notified_clone.store(true, Ordering::SeqCst);
        }
    });

    cache.rasterize_vector_image(vec_img.id, size, None);

    cache.add_rasterization_complete_listener(TEST_PIPELINE_ID, vec_img.id, size, callback);

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        if notified.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
/// Test if multiple rasterization requests rasterize the svg only once.
fn test_svg_rasterization_do_not_double_rasterize() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let satellite::net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    // Because we do not set image keys yet, the rasterization task will never finish, so we know the added tasks will stay in the queue.
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    assert_eq!(cache.number_of_rasterize_tasks(), 1);
}

#[test]
fn test_svg_rasterize_zero_size_fallback() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let satellite::net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(0, 100);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    let size = webrender_api::units::DeviceIntSize::new(100, 0);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    let size = webrender_api::units::DeviceIntSize::new(0, 0);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));

    assert!(matches!(
        cache.rasterize_vector_image(
            satellite::net_traits::image_cache::PendingImageId(99999),
            size,
            None
        ),
        RasterizationResult::InvalidSvgParameters
    ));
}

/// Load `svg` into a new image cache and rasterize it at `size`, returning the vector
/// image's metadata and the rasterized image.
fn load_and_rasterize_svg(
    svg: &str,
    size: webrender_api::units::DeviceIntSize,
) -> (ImageMetadata, RasterImage) {
    load_and_rasterize_svg_with_fonts(svg, size, Arc::new(DummyFontResolver))
}

/// [`load_and_rasterize_svg`] with fonts from `font_resolver`.
fn load_and_rasterize_svg_with_fonts(
    svg: &str,
    size: webrender_api::units::DeviceIntSize,
    font_resolver: Arc<dyn FontResolver>,
) -> (ImageMetadata, RasterImage) {
    let (cache, key_receiver, vector_image) = load_svg(svg, font_resolver);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let raster_image = loop {
        assert!(
            std::time::Instant::now() < deadline,
            "SVG was not rasterized"
        );
        handle_pending_key_requests(&cache, &key_receiver);
        match cache.rasterize_vector_image(vector_image.id, size, None) {
            RasterizationResult::Image(image) => break image,
            RasterizationResult::PendingRasterization => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            },
            RasterizationResult::InvalidSvgParameters => panic!("Invalid SVG parameters"),
        }
    };
    (vector_image.metadata, raster_image)
}

/// Load `svg` into a new image cache with fonts from `font_resolver`, returning the
/// cache and the loaded vector image.
fn load_svg(
    svg: &str,
    font_resolver: Arc<dyn FontResolver>,
) -> (
    Arc<dyn ImageCache>,
    Receiver<PipelineId>,
    satellite::net_traits::image_cache::VectorImage,
) {
    let (cache, key_receiver) = create_test_image_cache_with_fonts(font_resolver);
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg.as_bytes().to_vec().into()),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let vector_image = loop {
        assert!(std::time::Instant::now() < deadline, "SVG did not load");
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        if let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable {
            image: satellite::net_traits::image_cache::Image::Vector(vector_image),
            ..
        }) = cache.get_cached_image_status(url.clone(), &origin, None)
        {
            break vector_image;
        }
    };
    (cache, key_receiver, vector_image)
}

/// The premultiplied RGBA pixel at (`x`, `y`) of the first frame of `image`.
fn pixel_at(image: &RasterImage, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * image.metadata.width + x) * 4) as usize;
    image.bytes[offset..offset + 4].try_into().unwrap()
}

const RED: [u8; 4] = [255, 0, 0, 255];
const TRANSPARENT: [u8; 4] = [0, 0, 0, 0];

#[test]
fn test_svg_rasterization_pixels() {
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let svg = String::from_utf8(svg_image_bytes()).unwrap();
    let (metadata, image) = load_and_rasterize_svg(&svg, size);

    assert_eq!((metadata.width, metadata.height), (100, 100));
    assert_eq!((image.metadata.width, image.metadata.height), (100, 100));
    assert_eq!(image.format, PixelFormat::RGBA8);
    assert_eq!(pixel_at(&image, 50, 50), RED);
    assert_eq!(pixel_at(&image, 50, 12), RED);
    assert_eq!(pixel_at(&image, 2, 2), TRANSPARENT);
    assert_eq!(pixel_at(&image, 50, 7), TRANSPARENT);
}

#[test]
fn test_svg_natural_size_comes_from_view_box() {
    let size = webrender_api::units::DeviceIntSize::new(200, 50);
    let (metadata, image) = load_and_rasterize_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 50">
            <rect width="100" height="50" fill="red"/>
        </svg>"#,
        size,
    );

    assert_eq!((metadata.width, metadata.height), (200, 50));
    assert_eq!(pixel_at(&image, 50, 25), RED);
    assert_eq!(pixel_at(&image, 150, 25), TRANSPARENT);
}

#[test]
fn test_svg_without_size_or_view_box_is_300_by_150() {
    let size = webrender_api::units::DeviceIntSize::new(300, 150);
    let (metadata, image) = load_and_rasterize_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg">
            <rect width="50" height="50" fill="red"/>
        </svg>"#,
        size,
    );

    assert_eq!((metadata.width, metadata.height), (300, 150));
    assert_eq!(pixel_at(&image, 25, 25), RED);
    assert_eq!(pixel_at(&image, 75, 25), TRANSPARENT);
}

#[test]
fn test_svg_without_view_box_stretches_to_the_requested_size() {
    // Without a `viewBox` the image scales as if its `viewBox` were its natural size
    // with `preserveAspectRatio="none"`.
    let size = webrender_api::units::DeviceIntSize::new(200, 50);
    let (_, image) = load_and_rasterize_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <rect width="50" height="100" fill="red"/>
        </svg>"#,
        size,
    );

    assert_eq!((image.metadata.width, image.metadata.height), (200, 50));
    assert_eq!(pixel_at(&image, 5, 25), RED);
    assert_eq!(pixel_at(&image, 95, 45), RED);
    assert_eq!(pixel_at(&image, 105, 25), TRANSPARENT);
}

#[test]
fn test_svg_with_view_box_keeps_its_aspect_ratio() {
    let size = webrender_api::units::DeviceIntSize::new(200, 50);
    let (_, image) = load_and_rasterize_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
            <rect width="100" height="100" fill="red"/>
        </svg>"#,
        size,
    );

    // The square content is centred in the wider image.
    assert_eq!(pixel_at(&image, 100, 25), RED);
    assert_eq!(pixel_at(&image, 20, 25), TRANSPARENT);
    assert_eq!(pixel_at(&image, 180, 25), TRANSPARENT);
}

#[test]
fn test_svg_with_doctype_and_entities() {
    let size = webrender_api::units::DeviceIntSize::new(10, 10);
    let (_, image) = load_and_rasterize_svg(
        r#"<?xml version="1.0"?>
        <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN"
            "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd" [<!ENTITY paint "red">]>
        <svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <rect width="10" height="10" fill="&paint;"/>
        </svg>"#,
        size,
    );

    assert_eq!(pixel_at(&image, 5, 5), RED);
}

#[test]
fn test_svg_mask_pattern_and_nested_svg() {
    let size = webrender_api::units::DeviceIntSize::new(60, 20);
    let (_, image) = load_and_rasterize_svg(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20">
            <mask id="m" maskUnits="userSpaceOnUse" width="20" height="20">
                <rect width="10" height="20" fill="white"/>
            </mask>
            <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse">
                <rect width="5" height="10" fill="red"/>
            </pattern>
            <rect width="20" height="20" fill="red" mask="url(#m)"/>
            <rect x="20" width="20" height="20" fill="url(#p)"/>
            <svg x="40" width="20" height="20" viewBox="0 0 2 2">
                <rect width="1" height="2" fill="red"/>
            </svg>
        </svg>"##,
        size,
    );

    // Masked rect: only the half under the white part of the mask shows.
    assert_eq!(pixel_at(&image, 5, 10), RED);
    assert_eq!(pixel_at(&image, 15, 10), TRANSPARENT);
    // Pattern: 5px red stripes every 10px.
    assert_eq!(pixel_at(&image, 22, 10), RED);
    assert_eq!(pixel_at(&image, 27, 10), TRANSPARENT);
    assert_eq!(pixel_at(&image, 32, 10), RED);
    // Nested viewport: its left half is red.
    assert_eq!(pixel_at(&image, 45, 10), RED);
    assert_eq!(pixel_at(&image, 55, 10), TRANSPARENT);
}

#[test]
fn test_svg_nested_to_the_supported_depth() {
    // A stack overflow while rasterizing would abort the process.
    let size = webrender_api::units::DeviceIntSize::new(10, 10);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{}<rect width="10" height="10" fill="red"/>{}</svg>"#,
        "<g opacity='0.99'>".repeat(120),
        "</g>".repeat(120)
    );
    let (_, image) = load_and_rasterize_svg(&svg, size);

    let pixel = pixel_at(&image, 5, 5);
    assert_eq!(pixel[0..3], [pixel[3], 0, 0]);
    assert!(pixel[3] > 0);
}

#[test]
fn test_svg_with_zero_size_is_not_rasterized() {
    // With or without a viewBox, an SVG whose width or height is 0 does not render.
    for svg in [
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0">
            <rect width="10" height="10" fill="red"/>
        </svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="10" viewBox="0 0 10 10">
            <rect width="10" height="10" fill="red"/>
        </svg>"#,
    ] {
        let (cache, key_receiver, vector_image) = load_svg(svg, Arc::new(DummyFontResolver));
        assert_eq!(vector_image.metadata.width, 0);
        handle_pending_key_requests(&cache, &key_receiver);
        let size = webrender_api::units::DeviceIntSize::new(10, 10);
        assert!(matches!(
            cache.rasterize_vector_image(vector_image.id, size, None),
            RasterizationResult::InvalidSvgParameters
        ));
    }
}

#[test]
fn test_svg_text_uses_resolved_fonts() {
    let size = webrender_api::units::DeviceIntSize::new(200, 40);
    let font_resolver = Arc::new(OneFontResolver::default());
    let texts: String = (0..20)
        .map(|n| format!(r#"<text x="0" y="30" font-size="30" font-family="family{n}">AB</text>"#))
        .collect();
    let (_, image) = load_and_rasterize_svg_with_fonts(
        &format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 40">{texts}</svg>"#),
        size,
        font_resolver.clone(),
    );

    assert!(
        image
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 0),
        "the text was drawn"
    );
    // Each distinct request is resolved once.
    assert_eq!(font_resolver.requests.load(Ordering::Relaxed), 20);
}

#[test]
fn test_deeply_nested_svg_does_not_crash() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg">{}{}</svg>"#,
        "<g>".repeat(100_000),
        "</g>".repeat(100_000)
    );

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg.into_bytes().into()),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    // The document is rejected, so the load completes as a failed image.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        assert!(std::time::Instant::now() < deadline, "load did not finish");
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        match cache.get_cached_image_status(url.clone(), &origin, None) {
            ImageCacheResult::FailedToLoadOrDecode => break,
            ImageCacheResult::Available(_) => panic!("Deeply nested SVG should not load"),
            _ => {},
        }
    }
}
