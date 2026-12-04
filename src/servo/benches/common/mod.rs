/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared setup for the `crow` benchmarks.
//!
//! Servo can be initialized only once per process, so each benchmark binary
//! makes one [`BenchHarness`] in `main` and passes it to every benchmark it
//! runs. The harness drives a single [`WebView`] that renders into a
//! [`SoftwareRenderingContext`], so the benchmarks need no window or GPU.

// Each benchmark binary compiles this module and uses only part of it.
#![allow(dead_code)]

use std::cell::Cell;
use std::hint::black_box;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use criterion::{Bencher, Criterion};
use crow::{
    JSValue, LoadStatus, Preferences, Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate,
};
use dpi::PhysicalSize;
use embedder_traits::EventLoopWaker;
use paint_api::rendering_context::{RenderingContext, SoftwareRenderingContext};
use url::Url;

/// The size of the rendering context that every benchmark starts with.
pub const VIEWPORT: PhysicalSize<u32> = PhysicalSize {
    width: 800,
    height: 600,
};

/// How long the harness waits for the engine before it gives up. A benchmark
/// that hangs is a bug, and it is better to fail than to wait forever.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The longest the harness sleeps between turns of the event loop when the
/// engine has not woken it. It bounds the delay if a wake-up is missed.
const MAX_IDLE_WAIT: Duration = Duration::from_millis(1);

/// An [`EventLoopWaker`] that wakes the benchmark thread through a condition
/// variable, so that waiting for the engine neither spins the CPU nor adds a
/// fixed sleep to every measurement.
#[derive(Clone, Default)]
struct Waker(Arc<(Mutex<bool>, Condvar)>);

impl Waker {
    /// Waits until the engine wakes the event loop, or for at most
    /// [`MAX_IDLE_WAIT`].
    fn wait(&self) {
        let (lock, condvar) = &*self.0;
        let Ok(woken) = lock.lock() else {
            return;
        };
        let Ok((mut woken, _)) = condvar.wait_timeout_while(woken, MAX_IDLE_WAIT, |woken| !*woken)
        else {
            return;
        };
        *woken = false;
    }
}

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        let (lock, condvar) = &*self.0;
        if let Ok(mut woken) = lock.lock() {
            *woken = true;
            condvar.notify_one();
        }
    }
}

/// Counts the events of the [`WebView`] that the harness waits for.
#[derive(Default)]
struct Delegate {
    loads_completed: Cell<u64>,
    frames_ready: Cell<u64>,
}

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames_ready.set(self.frames_ready.get() + 1);
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        if matches!(status, LoadStatus::Complete | LoadStatus::Stopped) {
            self.loads_completed.set(self.loads_completed.get() + 1);
        }
    }
}

/// One Servo instance with one [`WebView`], for the benchmarks to drive.
pub struct BenchHarness {
    // The fields drop in order: the WebView goes before Servo, whose `Drop`
    // shuts the engine down.
    webview: WebView,
    delegate: Rc<Delegate>,
    rendering_context: Rc<SoftwareRenderingContext>,
    servo: Servo,
    waker: Waker,
}

impl BenchHarness {
    /// Starts Servo and opens a [`WebView`] on a blank page.
    pub fn new() -> Self {
        let rendering_context = Rc::new(
            SoftwareRenderingContext::new(VIEWPORT)
                .expect("Could not create a SoftwareRenderingContext"),
        );
        rendering_context
            .make_current()
            .expect("Could not make the rendering context current");

        // The benchmarks load only data: URLs, so make sure that a proxy from
        // the environment is never involved. Keep no earlier documents alive
        // in the session history: thousands of loads would otherwise keep
        // their pipelines and URLs, and every load would get slower.
        let preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            session_history_max_length: 0,
            ..Preferences::default()
        };

        let waker = Waker::default();
        let servo = ServoBuilder::default()
            .preferences(preferences)
            .event_loop_waker(Box::new(waker.clone()))
            .build();

        let delegate = Rc::new(Delegate::default());
        let webview = WebViewBuilder::new(&servo, rendering_context.clone())
            .delegate(delegate.clone())
            .url(Url::parse("about:blank").expect("about:blank is a valid URL"))
            .build();

        let harness = Self {
            webview,
            delegate,
            rendering_context,
            servo,
            waker,
        };
        harness.spin_until("the first load", || {
            harness.delegate.loads_completed.get() > 0
        });
        harness
    }

    pub fn servo(&self) -> &Servo {
        &self.servo
    }

    pub fn webview(&self) -> &WebView {
        &self.webview
    }

    pub fn rendering_context(&self) -> Rc<dyn RenderingContext> {
        self.rendering_context.clone()
    }

    /// Turns the event loop until `done` returns `true`. Panics after
    /// [`TIMEOUT`], naming `what` it was waiting for.
    pub fn spin_until(&self, what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        loop {
            self.servo.spin_event_loop();
            if done() {
                return;
            }
            assert!(
                start.elapsed() < TIMEOUT,
                "Timed out after {TIMEOUT:?} waiting for {what}"
            );
            self.waker.wait();
        }
    }

    /// Navigates the [`WebView`] to `url` and waits until the document and its
    /// subresources have loaded. This is the operation the page load
    /// benchmarks time, so it does not wait for rendering: call
    /// [`Self::settle`] afterwards, outside the measurement.
    pub fn load(&self, url: Url) {
        let loads_before = self.delegate.loads_completed.get();
        self.webview.load(url);
        self.spin_until("a page load", || {
            self.delegate.loads_completed.get() > loads_before
        });
    }

    /// Loads an HTML document given as a string, for a benchmark to work on,
    /// and waits until it has been rendered.
    pub fn load_html(&self, html: &str) {
        self.load(html_url(html));
        self.settle();
    }

    /// Brings the engine back to a quiet state between iterations: drops the
    /// session history and waits until the rendering is up to date. Without
    /// this, the rendering scheduled by one iteration would be painted during
    /// the next one and counted in its time.
    pub fn settle(&self) {
        self.webview.clear_session_history();
        self.screenshot();
    }

    /// Times `routine` like [`Bencher::iter`], but calls [`Self::settle`]
    /// after each run, outside the measured time. Use it for anything that
    /// changes the page, loads a document or otherwise schedules rendering.
    pub fn iter_settled<O>(&self, b: &mut Bencher<'_>, mut routine: impl FnMut() -> O) {
        b.iter_custom(|iterations| {
            let mut total = Duration::ZERO;
            for _ in 0..iterations {
                let start = Instant::now();
                black_box(routine());
                total += start.elapsed();
                self.settle();
            }
            total
        });
    }

    /// Evaluates `script` in the current document and returns its value.
    /// Panics if the script throws, since a benchmark that fails is measuring
    /// the wrong thing.
    pub fn evaluate(&self, script: &str) -> JSValue {
        let result = Rc::new(Cell::new(None));
        let callback_result = result.clone();
        self.webview.evaluate_javascript(script, move |value| {
            callback_result.set(Some(value));
        });

        let mut value = None;
        self.spin_until("a script to finish", || {
            value = value.take().or_else(|| result.take());
            value.is_some()
        });
        match value {
            Some(Ok(value)) => value,
            Some(Err(error)) => panic!("Script failed: {error:?}\n{script}"),
            None => unreachable!("spin_until returned before the script finished"),
        }
    }

    /// Waits until the rendering is up to date and reads back the pixels of
    /// the whole viewport. Returns the width and height of the image.
    pub fn screenshot(&self) -> (u32, u32) {
        let result = Rc::new(Cell::new(None));
        let callback_result = result.clone();
        self.webview.take_screenshot(None, move |image| {
            callback_result.set(Some(image.map(|image| image.dimensions())));
        });

        let mut value = None;
        self.spin_until("a screenshot", || {
            value = value.take().or_else(|| result.take());
            value.is_some()
        });
        match value {
            Some(Ok(dimensions)) => dimensions,
            Some(Err(error)) => panic!("Screenshot failed: {error:?}"),
            None => unreachable!("spin_until returned before the screenshot finished"),
        }
    }

    /// Resizes the [`WebView`] and its rendering context.
    pub fn resize(&self, size: PhysicalSize<u32>) {
        self.webview.resize(size);
    }

    /// The number of frames the engine has made ready to paint so far.
    pub fn frames_ready(&self) -> u64 {
        self.delegate.frames_ready.get()
    }
}

/// Makes a `data:` URL for an HTML document.
pub fn html_url(html: &str) -> Url {
    // A `data:` URL keeps most characters as they are, but `%` starts an
    // escape, `#` starts the fragment, and the URL parser drops tabs and
    // newlines and trims control characters and spaces at the ends.
    let mut encoded = String::with_capacity(html.len());
    for character in html.chars() {
        if matches!(character, '%' | '#' | ' ') || character.is_ascii_control() {
            encoded.push_str(&format!("%{:02X}", character as u32));
        } else {
            encoded.push(character);
        }
    }
    Url::parse(&format!("data:text/html;charset=utf-8,{encoded}"))
        .expect("A data: URL with escaped content is valid")
}

/// A document with `count` nested `<div>` elements, each with some text and a
/// class, to give the style system and layout something to do.
pub fn dom_page(count: usize) -> String {
    let mut html = String::from(
        "<!DOCTYPE html><html><head><style>\
         .item { padding: 2px; margin: 1px; border: 1px solid gray; }\
         .item:nth-child(2n) { background: lightgray; }\
         .item > span { font-weight: bold; }\
         .alternate .item { margin: 2px; border-color: black; }\
         </style></head><body><div id=root>",
    );
    for index in 0..count {
        html.push_str(&format!(
            "<div class=item id=item{index}><span>Item {index}</span> \
             Lorem ipsum dolor sit amet, consectetur adipiscing elit.</div>"
        ));
    }
    html.push_str("</div></body></html>");
    html
}

/// A document with `count` paragraphs of wrapping text, for text shaping and
/// line breaking.
pub fn text_page(count: usize) -> String {
    let paragraph = "Sed ut perspiciatis unde omnis iste natus error sit voluptatem \
                     accusantium doloremque laudantium, totam rem aperiam, eaque ipsa quae \
                     ab illo inventore veritatis et quasi architecto beatae vitae dicta sunt \
                     explicabo. Nemo enim ipsam voluptatem quia voluptas sit aspernatur.";
    let mut html = String::from(
        "<!DOCTYPE html><html><head><style>\
         p { font-family: serif; font-size: 16px; line-height: 1.4; }\
         </style></head><body>",
    );
    for _ in 0..count {
        html.push_str("<p>");
        html.push_str(paragraph);
        html.push_str("</p>");
    }
    html.push_str("</body></html>");
    html
}

/// A `<table>` with `rows` rows of 8 cells, for table layout.
pub fn table_page(rows: usize) -> String {
    let mut html = String::from(
        "<!DOCTYPE html><html><head><style>\
         td { border: 1px solid black; padding: 2px; }\
         </style></head><body><table>",
    );
    for row in 0..rows {
        html.push_str("<tr>");
        for column in 0..8 {
            html.push_str(&format!("<td>{row}:{column}</td>"));
        }
        html.push_str("</tr>");
    }
    html.push_str("</table></body></html>");
    html
}

/// The Criterion configuration for the engine benchmarks. Each sample turns
/// the whole engine, so the measurement time is longer than Criterion's
/// default and the sample count is lower. Command-line flags such as
/// `--sample-size`, `--measurement-time` and `--quick` still take precedence.
pub fn criterion() -> Criterion {
    Criterion::default()
        .sample_size(30)
        .measurement_time(Duration::from_secs(10))
        .warm_up_time(Duration::from_secs(3))
        .configure_from_args()
}
