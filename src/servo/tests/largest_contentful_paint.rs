/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last `WebView` or delegate handle closes the webview, so the
// tests clone them even where clippy thinks the clone is redundant.
#![allow(clippy::redundant_clone)]

//! Largest Contententful Paint JS API unit tests.
mod common;

use std::rc::Rc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use euclid::Point2D;
use satellite::config::prefs::Preferences;
use satellite::{InputEvent, JSValue, MouseButton, MouseMoveEvent, WebView, WebViewBuilder};
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready, wait_for_webview_scene_to_be_up_to_date,
};

/// Polls `condition` until it holds, failing the test after ten seconds.
macro_rules! wait_until {
    ($condition:expr) => {{
        let deadline = Instant::now() + Duration::from_secs(10);
        while !$condition {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {}",
                stringify!($condition)
            );
            sleep(Duration::from_millis(1));
        }
    }};
}

// Page with a single 50x50 red square image using a data URL.
static DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE: &str = "data:text/html,<!DOCTYPE html>\
<div><img src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEklEQVQIW2P8z8AARAwMjDAGACwBA/+8RVWvAAAAAElFTkSuQmCC'\
style='width: 50px; height: 50px;'></div>";

// A 1x1 and a 10x10 red PNG.
static ONE_PIXEL_IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
static TEN_PIXEL_IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFElEQVR4nGP4z8DwnxjMMKqQvgoBksPHOas6/LEAAAAASUVORK5CYII=";

// Observer script that buffers all largest-contentful-paint entries
// into `window.lcpEntries`.
static OBSERVER_SCRIPT: &str = "
    window.lcpEntries = [];
    new PerformanceObserver(list => {
        window.lcpEntries.push(...list.getEntries());
    }).observe({type: 'largest-contentful-paint', buffered: true});
";

// Script that appends a 100x100 image and sets `window.image2Done` once it has
// been loaded and painted.
static APPEND_LARGER_IMAGE_SCRIPT: &str = r#"
    window.image2Done = false;
    (async () => {
        const img = document.createElement('img');
        img.id = 'image2';
        img.style.width = '100px';
        img.style.height = '100px';
        img.src = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFElEQVR4nGP4z8DwnxjMMKqQvgoBksPHOas6/LEAAAAASUVORK5CYII=';
        document.body.appendChild(img);
        await new Promise(resolve => { img.addEventListener('load', resolve); });
        await new Promise(resolve => requestAnimationFrame(() => resolve()));
        window.image2Done = true;
    })();
"#;

fn lcp_entry_count(servo_test: &ServoTest, webview: &WebView) -> usize {
    match evaluate_javascript(servo_test, webview.clone(), "window.lcpEntries.length;")
        .expect("Should always be able to get LCP count")
    {
        JSValue::Number(number) => number as usize,
        value => unreachable!("Got an unexpected lcpEntries value: {value:?}"),
    }
}

/// The sizes of the buffered LCP entries, in the order they were reported.
fn lcp_entry_sizes(servo_test: &ServoTest, webview: &WebView) -> String {
    match evaluate_javascript(
        servo_test,
        webview.clone(),
        "window.lcpEntries.map(entry => entry.size).join(',');",
    ) {
        Ok(JSValue::String(sizes)) => sizes,
        value => unreachable!("Got an unexpected lcpEntries value: {value:?}"),
    }
}

/// Waits until the frames already rendered are presented and the page has run `count`
/// more animation frames.
fn wait_for_frames(servo_test: &ServoTest, webview: &WebView, count: usize) {
    // Paint sends paint metrics once a frame is presented: let the frames already
    // rendered be presented first.
    wait_for_webview_scene_to_be_up_to_date(servo_test, webview);
    let script = format!(
        "window.framesDone = false;
        (async () => {{
            for (let i = 0; i < {count}; i++) {{
                await new Promise(resolve => requestAnimationFrame(() => resolve()));
            }}
            window.framesDone = true;
        }})();"
    );
    if let Err(err) = evaluate_javascript(servo_test, webview.clone(), script) {
        panic!("Failed to evaluate the frame script: {:?}", err);
    }
    wait_until!(
        evaluate_javascript(servo_test, webview.clone(), "window.framesDone === true;") ==
            Ok(JSValue::Boolean(true))
    );
}

/// Appends an image with the given data URL, displayed at `size` CSS pixels square with
/// the extra inline `style`, and waits until it has loaded and a frame has rendered it.
fn append_image(servo_test: &ServoTest, webview: &WebView, src: &str, size: u32, style: &str) {
    let script = format!(
        "window.imageDone = false;
        (async () => {{
            const img = document.createElement('img');
            img.style.width = '{size}px';
            img.style.height = '{size}px';
            img.style.cssText += '{style}';
            img.src = '{src}';
            document.body.appendChild(img);
            await new Promise(resolve => {{ img.addEventListener('load', resolve); }});
            await new Promise(resolve => requestAnimationFrame(() => resolve()));
            window.imageDone = true;
        }})();"
    );
    if let Err(err) = evaluate_javascript(servo_test, webview.clone(), script) {
        panic!("Failed to evaluate the append image script: {:?}", err);
    }
    wait_until!(
        evaluate_javascript(servo_test, webview.clone(), "window.imageDone === true;") ==
            Ok(JSValue::Boolean(true))
    );
}

#[test]
fn test_largest_contentful_paint_js_api() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE).unwrap())
        .build();

    // Wait for the page to load and render before evaluating the LCP to ensure we don't miss LCP candidate.
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }

    // The single image should produce exactly one LCP entry.
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 1);

    // Check the entry's fields.
    let lcp = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.lcpEntries[0].toJSON();",
    );
    if let Ok(JSValue::Object(obj)) = lcp {
        assert_eq!(
            obj.get("name"),
            Some(JSValue::String(String::new())).as_ref()
        );
        assert_eq!(obj.get("duration"), Some(JSValue::Number(0.0)).as_ref());
        assert_eq!(
            obj.get("entryType"),
            Some(JSValue::String("largest-contentful-paint".into())).as_ref()
        );
        assert_eq!(obj.get("size"), Some(JSValue::Number(4.0)).as_ref());
        assert!(obj.contains_key("renderTime"));
        assert!(obj.contains_key("loadTime"));
        // The entry's element should be present while the image is attached.
        assert!(obj.get("element") != Some(JSValue::Null).as_ref());
    } else {
        panic!("No entries for Largest Contentful Paint were recorded.");
    }

    // Removing the image detaches it from the DOM, so the entry's element
    // should become null and its id should become the empty string.
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.querySelector('img').remove();",
    ) {
        panic!("Failed to remove the image: {:?}", err);
    }
    assert_eq!(
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.lcpEntries[0].element === null;"
        ),
        Ok(JSValue::Boolean(true))
    );
}

#[test]
fn test_largest_contentful_paint_js_api_with_mouse_move() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }

    // The initial image should produce exactly one LCP entry.
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 1);

    // A mouse move is not an activation-triggering input event, so it should not
    // halt LCP calculation.
    webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
        DevicePoint::new(10., 10.).into(),
    )));

    // Append a larger image
    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), APPEND_LARGER_IMAGE_SCRIPT)
    {
        panic!("Failed to evaluate append image script: {:?}", err);
    }

    // Wait for the larger image to load and a rendering update to happen.
    wait_until!(
        evaluate_javascript(&servo_test, webview.clone(), "window.image2Done === true;") ==
            Ok(JSValue::Boolean(true))
    );

    // Wait for the larger image's LCP entry to be reported.
    wait_until!(lcp_entry_count(&servo_test, &webview) > 1);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 2);
}

#[test]
fn test_largest_contentful_paint_js_api_with_mouse_click_and_reload() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    // Observe all largest-contentful-paint entries (buffered).
    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }

    // The initial image should produce exactly one LCP entry.
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 1);

    // Input events are delivered asynchronously, so make the page report when
    // it has actually received the click.
    if let Err(error) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.mouseDownDispatched = false; \
         window.addEventListener('mousedown', () => { \
             window.mouseDownDispatched = true; \
         }, { once: true });",
    ) {
        panic!("Failed to install mousedown listener: {:?}", error);
    }

    // Simulate a click, which should halt LCP calculation.
    click_at_point(&webview, Point2D::new(1., 1.), MouseButton::Primary);

    // The click reaches script through hit testing, after scripts sent later, so wait
    // until script has dispatched it: LCP halts before the first listener runs.
    wait_until!(
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.mouseDownDispatched === true;",
        ) == Ok(JSValue::Boolean(true))
    );

    // Append a larger image; it should not be reported because LCP is halted.
    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), APPEND_LARGER_IMAGE_SCRIPT)
    {
        panic!("Failed to evaluate append image script: {:?}", err);
    }

    // Wait for the larger image to load and a rendering update to happen.
    wait_until!(
        evaluate_javascript(&servo_test, webview.clone(), "window.image2Done === true;") ==
            Ok(JSValue::Boolean(true))
    );

    // The LCP entry count should still be 1: neither the larger image nor the
    // frames rendered after the click were reported.
    // Let a few more frames render, so that an entry reported late is counted.
    wait_for_frames(&servo_test, &webview, 5);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 1);

    // Reloading the WebView should re-enable LCP reporting.
    webview.reload();
    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }

    // After reload, it should produce exactly one LCP entry.
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_count(&servo_test, &webview), 1);
}

/// A frame that paints nothing larger keeps the current candidate, so an image smaller
/// than it is never reported, even when painted after such a frame.
#[test]
fn test_largest_contentful_paint_ignores_a_smaller_image_painted_later() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);

    // Frames that paint no new content.
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.body.style.backgroundColor = 'blue';",
    ) {
        panic!("Failed to change the background: {:?}", err);
    }
    wait_for_frames(&servo_test, &webview, 3);

    // A 1x1 image is smaller than the 2x2 candidate.
    append_image(&servo_test, &webview, ONE_PIXEL_IMAGE, 50, "");

    // A 10x10 image is larger. Entries are reported in order, so once its entry is
    // there, an entry for the smaller image would be too.
    append_image(&servo_test, &webview, TEN_PIXEL_IMAGE, 100, "");
    wait_until!(lcp_entry_count(&servo_test, &webview) >= 2);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_sizes(&servo_test, &webview), "4,100");
}

/// Candidates are measured against the viewport as it is now, so content that only a
/// resize brought into view is reported.
#[test]
fn test_largest_contentful_paint_uses_the_resized_viewport() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(DATA_URL_FOR_PAGE_WITH_SINGLE_RED_SQUARE).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(&servo_test, webview.clone(), OBSERVER_SCRIPT) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }
    wait_until!(lcp_entry_count(&servo_test, &webview) > 0);

    // Grow the viewport from 500 to 600 pixels, then add an image that lies entirely in
    // the part the resize exposed.
    webview.resize(PhysicalSize::new(600, 600));
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &webview);
    append_image(
        &servo_test,
        &webview,
        TEN_PIXEL_IMAGE,
        50,
        "position: absolute; left: 520px; top: 520px;",
    );

    wait_until!(lcp_entry_count(&servo_test, &webview) >= 2);
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_sizes(&servo_test, &webview), "4,100");
}

/// Content that fills a same-origin iframe is compared with the top-level page's
/// viewport, not the iframe's, so it is reported.
#[test]
fn test_largest_contentful_paint_in_an_iframe_uses_the_top_level_viewport() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let page = format!(
        "data:text/html,<!DOCTYPE html><body style='margin: 0'>\
        <iframe id='frame' style='border: 0; width: 200px; height: 200px' \
        srcdoc=\"<body style='margin: 0'><img src='{TEN_PIXEL_IMAGE}' \
        style='display: block; width: 200px; height: 200px'>\"></iframe>"
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    // Observe the iframe's entries, buffered, from the top-level page.
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "const frame = document.getElementById('frame').contentWindow;
        frame.lcpEntries = [];
        new frame.PerformanceObserver(list => {
            frame.lcpEntries.push(...list.getEntries());
        }).observe({type: 'largest-contentful-paint', buffered: true});",
    ) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }

    let frame_entry_sizes = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "document.getElementById('frame').contentWindow.lcpEntries
                .map(entry => entry.size).join(',');",
        )
    };
    wait_until!(frame_entry_sizes() != Ok(JSValue::String(String::new())));
    // A duplicate entry would arrive within a frame or two.
    wait_for_frames(&servo_test, &webview, 2);
    // A 10x10 image displayed at 200x200.
    assert_eq!(frame_entry_sizes(), Ok(JSValue::String("100".into())));
}

/// A slot change restyles every slotted element, but those that stay slotted never left
/// the page, so Container Timing doesn't report them again.
#[test]
fn test_container_timing_ignores_elements_that_stay_slotted() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            container_timing_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let page = format!(
        "data:text/html,<!DOCTYPE html><body style='margin: 0'><div id='host'>\
        <div containertiming='slotted'><img src='{TEN_PIXEL_IMAGE}' \
        style='display: block; width: 100px; height: 100px'></div></div>"
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.getElementById('host').attachShadow({mode: 'open'}).innerHTML = '<slot></slot>';
        window.containerEntries = [];
        new PerformanceObserver(list => {
            window.containerEntries.push(...list.getEntries());
        }).observe({type: 'container', buffered: true});",
    ) {
        panic!("Failed to evaluate the container timing script: {:?}", err);
    }

    let entry_count = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.containerEntries.length;",
        )
    };
    wait_until!(entry_count() != Ok(JSValue::Number(0.0)));
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(entry_count(), Ok(JSValue::Number(1.0)));

    // Slot another element: the slot's assignment changes, and the slotted container
    // is restyled.
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.getElementById('host').append(document.createElement('span'));",
    ) {
        panic!("Failed to evaluate the slot change script: {:?}", err);
    }
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(entry_count(), Ok(JSValue::Number(1.0)));
}

/// With a viewport meta tag's `initial-scale`, the visual viewport is the layout viewport
/// that the scale already shrank, and content is compared with that, not with a viewport
/// shrunk twice.
#[test]
fn test_largest_contentful_paint_with_an_initial_scale() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            largest_contentful_paint_enabled: true,
            viewport_meta_enabled: true,
            dom_visual_viewport_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let page = "data:text/html,<!DOCTYPE html>\
        <meta name='viewport' content='width=device-width, initial-scale=2'>\
        <body style='margin: 0'>";
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(page).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);
    // The scale is applied at once, but the viewports only shrink after a round trip to
    // paint: wait until the 500x500 window is a 250x250 layout and visual viewport.
    wait_until!(
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "[visualViewport.scale, visualViewport.width, visualViewport.height,
                innerWidth, innerHeight].join(',');",
        ) == Ok(JSValue::String("2,250,250,250,250".into()))
    );

    // A square covering half the viewport's area: well under it, but more than the area
    // of a viewport shrunk by the scale a second time (125x125).
    let side = 177;
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.lcpEntries = [];
        new PerformanceObserver(list => {
            window.lcpEntries.push(...list.getEntries());
        }).observe({type: 'largest-contentful-paint', buffered: true});",
    ) {
        panic!("Failed to evaluate LCP observer script: {:?}", err);
    }
    append_image(
        &servo_test,
        &webview,
        TEN_PIXEL_IMAGE,
        side,
        "display: block",
    );

    wait_until!(!lcp_entry_sizes(&servo_test, &webview).is_empty());
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(lcp_entry_sizes(&servo_test, &webview), "100");
}

/// A container moved to another parent never left the page, so Container Timing doesn't
/// report it again.
#[test]
fn test_container_timing_ignores_a_moved_container() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            container_timing_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let page = format!(
        "data:text/html,<!DOCTYPE html><body style='margin: 0'><div id='first'>\
        <div id='container' containertiming='moved'><img src='{TEN_PIXEL_IMAGE}' \
        style='display: block; width: 100px; height: 100px'></div></div>\
        <div id='second'></div>"
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.containerEntries = [];
        new PerformanceObserver(list => {
            window.containerEntries.push(...list.getEntries());
        }).observe({type: 'container', buffered: true});",
    ) {
        panic!("Failed to evaluate the container timing script: {:?}", err);
    }

    let entry_count = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.containerEntries.length;",
        )
    };
    wait_until!(entry_count() != Ok(JSValue::Number(0.0)));
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(entry_count(), Ok(JSValue::Number(1.0)));

    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.getElementById('second').append(document.getElementById('container'));",
    ) {
        panic!("Failed to evaluate the move script: {:?}", err);
    }
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(entry_count(), Ok(JSValue::Number(1.0)));
}

/// A container removed from the page is forgotten once the page lays out without it, so
/// Container Timing reports it again when it comes back, as Chromium does.
#[test]
fn test_container_timing_reports_a_reinserted_container() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let preferences = Preferences {
            container_timing_enabled: true,
            ..Preferences::default()
        };
        builder.preferences(preferences)
    });

    let page = format!(
        "data:text/html,<!DOCTYPE html><body style='margin: 0'>\
        <div id='container' containertiming='reinserted'><img src='{TEN_PIXEL_IMAGE}' \
        style='display: block; width: 100px; height: 100px'></div>"
    );
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page).unwrap())
        .build();

    show_webview_and_wait_for_rendering_to_be_ready(&servo_test, &webview, &delegate);

    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.containerEntries = [];
        new PerformanceObserver(list => {
            window.containerEntries.push(...list.getEntries());
        }).observe({type: 'container', buffered: true});",
    ) {
        panic!("Failed to evaluate the container timing script: {:?}", err);
    }

    let entry_count = || {
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "window.containerEntries.length;",
        )
    };
    wait_until!(entry_count() != Ok(JSValue::Number(0.0)));
    wait_for_frames(&servo_test, &webview, 2);
    assert_eq!(entry_count(), Ok(JSValue::Number(1.0)));

    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "window.container = document.getElementById('container');
        window.container.remove();",
    ) {
        panic!("Failed to evaluate the removal script: {:?}", err);
    }
    wait_for_frames(&servo_test, &webview, 2);
    if let Err(err) = evaluate_javascript(
        &servo_test,
        webview.clone(),
        "document.body.append(window.container);",
    ) {
        panic!("Failed to evaluate the reinsertion script: {:?}", err);
    }
    wait_until!(entry_count() == Ok(JSValue::Number(2.0)));
}
