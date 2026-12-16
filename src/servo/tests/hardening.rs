/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dropping the last `WebView` or delegate handle closes the webview, so the
// tests clone them even where clippy thinks the clone is redundant.
#![allow(clippy::redundant_clone)]

//! Tests of the engine controls that an embedder uses to protect its users: what
//! Satellite's everyday edition relies on. See `chrome/edition.rs`.
mod common;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use http::HeaderValue;
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use satellite::net::test_util::{
    Server, make_body, make_server, make_ssl_server, make_ssl_server_with_other_certificate,
    replace_host_table,
};
use satellite::paint_api::rendering_context::RenderingContext;
use satellite::{
    CreateNewWebViewRequest, JSValue, LoadStatus, MouseButton, NavigationRequest, Preferences,
    WebView, WebViewBuilder, WebViewDelegate,
};
use url::Url;
use webrender_api::units::DevicePoint;

use crate::common::{ServoTest, click_at_point, evaluate_javascript};

/// Records the navigations that pages ask for, and refuses them unless `allow` is set.
#[derive(Default)]
struct RefusingDelegate {
    allow: Cell<bool>,
    requests: RefCell<Vec<(Url, bool)>>,
    loads: Cell<usize>,
}

impl WebViewDelegate for RefusingDelegate {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        self.requests
            .borrow_mut()
            .push((request.url.clone(), request.is_for_main_frame()));
        if self.allow.get() {
            request.allow();
        } else {
            request.deny();
        }
    }

    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        if status == LoadStatus::Complete {
            self.loads.set(self.loads.get() + 1);
        }
    }
}

fn servo_test(customize: impl FnOnce(&mut Preferences)) -> ServoTest {
    ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences {
            network_http_proxy_uri: String::new(),
            network_https_proxy_uri: String::new(),
            ..Preferences::default()
        };
        customize(&mut preferences);
        builder.preferences(preferences)
    })
}

fn open(servo_test: &ServoTest, url: Url) -> (WebView, Rc<RefusingDelegate>) {
    let delegate = Rc::new(RefusingDelegate::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url)
        .build();
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() == 0);
    (webview, delegate)
}

fn serve_html(
    html: String,
) -> impl Fn(HyperRequest<Incoming>, &mut HyperResponse<BoxBody<Bytes, hyper::Error>>) {
    move |_, response| {
        response
            .headers_mut()
            .insert("Content-Type", HeaderValue::from_static("text/html"));
        *response.body_mut() = make_body(html.clone().into_bytes());
    }
}

/// A file that a page should not be able to read, removed when this is dropped.
struct LocalFile(PathBuf);

impl LocalFile {
    fn new(name: &str, contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!("satellite-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        Self(path)
    }

    fn page(name: &str) -> Self {
        Self::new(&format!("{name}.html"), "<title>secret</title>")
    }

    fn image(name: &str) -> Self {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>";
        Self::new(&format!("{name}.svg"), svg)
    }

    fn url(&self) -> Url {
        Url::from_file_path(&self.0).unwrap()
    }
}

impl Drop for LocalFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn test_navigation_requests_tell_main_frames_from_nested_ones() {
    let servo_test = servo_test(|_| {});
    let page = "data:text/html,<iframe srcdoc='frame'></iframe>";
    let (webview, delegate) = open(&servo_test, Url::parse(page).unwrap());

    for (script, url, is_main_frame) in [
        (
            "frames[0].location = 'about:blank?a'",
            "about:blank?a",
            false,
        ),
        ("location = 'about:blank?b'", "about:blank?b", true),
    ] {
        let _ = evaluate_javascript(&servo_test, webview.clone(), format!("{script}; 0"));
        let waiting = delegate.clone();
        servo_test.spin(move || waiting.requests.borrow().is_empty());
        assert_eq!(
            delegate.requests.take(),
            vec![(Url::parse(url).unwrap(), is_main_frame)]
        );
    }
}

/// Loading a `javascript:` URL from the embedder must not run it in the open page.
#[test]
fn test_embedder_loads_do_not_run_scripts_in_the_page() {
    let servo_test = servo_test(|_| {});
    let (server, url) = make_server(serve_html("<title>page</title>".to_owned()));
    let (webview, delegate) = open(&servo_test, url.as_url().clone());

    let script = "javascript://x/%0alocalStorage.setItem('ran','yes')";
    webview.load(Url::parse(script).unwrap());
    servo_test.spin(move || delegate.loads.get() < 2);

    let (webview, _delegate) = open(&servo_test, url.as_url().clone());
    let ran = evaluate_javascript(&servo_test, webview.clone(), "localStorage.getItem('ran')");
    assert_eq!(ran, Ok(JSValue::Null));
    server.close();
}

/// The number of `file:` images that load in the page at `url`, which must count them in
/// the variable `loaded`.
fn images_loaded(servo_test: &ServoTest, url: Url) -> JSValue {
    let (webview, _delegate) = open(servo_test, url);
    evaluate_javascript(servo_test, webview.clone(), "loaded").unwrap()
}

fn page_with_image(image: &LocalFile) -> String {
    format!(
        "<script>var loaded = 0</script><img src='{}' onload='loaded++'>",
        image.url()
    )
}

fn web_page_images_loaded(servo_test: &ServoTest, image: &LocalFile) -> JSValue {
    let (server, url) = make_server(serve_html(page_with_image(image)));
    let loaded = images_loaded(servo_test, url.as_url().clone());
    server.close();
    loaded
}

#[test]
fn test_only_local_pages_can_load_files_when_the_web_cannot() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let image = LocalFile::image("restricted");

    assert_eq!(
        web_page_images_loaded(&servo_test, &image),
        JSValue::Number(0.0)
    );
    // An opaque origin that is not a file's is still the web's.
    let data = format!("data:text/html,{}", page_with_image(&image));
    assert_eq!(
        images_loaded(&servo_test, Url::parse(&data).unwrap()),
        JSValue::Number(0.0)
    );

    // The embedder can open a file, and that page can use other files.
    let page = LocalFile::new("restricted.html", &page_with_image(&image));
    assert_eq!(images_loaded(&servo_test, page.url()), JSValue::Number(1.0));
}

/// Whether a web page, sandboxed or not, can navigate to a `file:` page when the
/// embedder doesn't refuse it.
fn web_page_opens_file(servo_test: &ServoTest, sandboxed: bool) -> bool {
    let file = LocalFile::page(if sandboxed { "sandboxed" } else { "navigation" });
    let (server, url) = make_server(move |request, response| {
        serve_html("<title>web</title>".to_owned())(request, response);
        if sandboxed {
            // This gives the page an opaque origin, as the embedder's loads have.
            response.headers_mut().insert(
                "Content-Security-Policy",
                HeaderValue::from_static("sandbox allow-scripts"),
            );
        }
    });
    let (webview, delegate) = open(servo_test, url.as_url().clone());

    delegate.allow.set(true);
    let script = format!("location = '{}'; 0", file.url());
    let _ = evaluate_javascript(servo_test, webview.clone(), script);
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 2);
    server.close();
    webview.page_title().as_deref() == Some("secret")
}

#[test]
fn test_web_pages_cannot_navigate_to_files_when_restricted() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    assert!(!web_page_opens_file(&servo_test, false));
    assert!(!web_page_opens_file(&servo_test, true));
}

/// Opens the webviews that pages ask for, and allows a navigation to a `file:` address only
/// when a `file:` page started it, as the browser does.
struct PopupDelegate {
    rendering_context: Rc<dyn RenderingContext>,
    popup: RefCell<Option<WebView>>,
    from_file_page: RefCell<Vec<bool>>,
    new_frame_ready: Cell<bool>,
}

impl WebViewDelegate for PopupDelegate {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        let from_file_page = request.is_from_file_page();
        self.from_file_page.borrow_mut().push(from_file_page);
        if from_file_page || request.url.scheme() != "file" {
            request.allow();
        } else {
            request.deny();
        }
    }

    fn request_create_new(&self, parent: WebView, request: CreateNewWebViewRequest) {
        let popup = request
            .builder(self.rendering_context.clone())
            .delegate(parent.delegate())
            .build();
        self.popup.borrow_mut().replace(popup);
    }

    fn notify_new_frame_ready(&self, _: WebView) {
        self.new_frame_ready.set(true);
    }
}

/// How a page opens a URL in a new webview.
#[derive(Clone, Copy)]
enum Opening {
    /// With `window.open`.
    Script,
    /// The user middle-clicks a link, which opens it in a new webview.
    MiddleClick,
}

/// A page that fills the window with a link to `target`.
fn page_with_link(target: &Url) -> String {
    format!("<a href='{target}' style='display: block; height: 100vh'>link</a>")
}

/// Open `target` in a new webview from a page at `opener`. Returns whether a `file:` page
/// started that navigation, and the new webview.
fn open_in_new_webview(
    servo_test: &ServoTest,
    opener: Url,
    target: &Url,
    opening: Opening,
) -> (Vec<bool>, Option<WebView>) {
    let delegate = Rc::new(PopupDelegate {
        rendering_context: servo_test.rendering_context.clone(),
        popup: RefCell::default(),
        from_file_page: RefCell::default(),
        new_frame_ready: Cell::default(),
    });
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(opener)
        .build();
    let loading = webview.clone();
    servo_test.spin(move || loading.load_status() != LoadStatus::Complete);

    match opening {
        Opening::Script => {
            let script = format!("window.open('{target}'); 0");
            let _ = evaluate_javascript(servo_test, webview.clone(), script);
        },
        Opening::MiddleClick => {
            // The click needs a frame of the page to find the link.
            delegate.new_frame_ready.set(false);
            let script = "requestAnimationFrame(() => document.body.style.background = 'red'); 0";
            let _ = evaluate_javascript(servo_test, webview.clone(), script);
            let waiting = delegate.clone();
            servo_test.spin(move || !waiting.new_frame_ready.get());
            click_at_point(&webview, DevicePoint::new(10., 10.), MouseButton::Auxiliary);
        },
    }
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.from_file_page.borrow().is_empty());
    // The new webview holds the delegate, so the delegate must not keep holding it.
    let popup = delegate.popup.take();
    (delegate.from_file_page.take(), popup)
}

/// A `file:` page can open another file in a new webview, which is not a `file:` page
/// yet, and a web page can't. That holds for `window.open` and for a link that the user
/// opens in a new webview.
#[test]
fn test_file_pages_can_open_files_in_new_webviews() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let target = LocalFile::page("popup");
    let opener = LocalFile::new("opener.html", &page_with_link(&target.url()));
    let (server, url) = make_server(serve_html(page_with_link(&target.url())));
    for opening in [Opening::Script, Opening::MiddleClick] {
        let (from_file_page, popup) =
            open_in_new_webview(&servo_test, opener.url(), &target.url(), opening);
        assert_eq!(from_file_page, vec![true]);
        let popup = popup.expect("no new webview");
        let waiting = popup.clone();
        servo_test.spin(move || waiting.page_title().as_deref() != Some("secret"));

        let (from_file_page, _popup) =
            open_in_new_webview(&servo_test, url.as_url().clone(), &target.url(), opening);
        assert_eq!(from_file_page, vec![false]);
    }
    server.close();
}

/// A link that the user opens in a new webview from a web page opens a web page there.
#[test]
fn test_web_pages_can_open_links_in_new_webviews() {
    let servo_test = servo_test(|_| {});
    let (target_server, target) = make_server(serve_html("<title>target</title>".to_owned()));
    let (server, url) = make_server(serve_html(page_with_link(target.as_url())));
    let (from_file_page, popup) = open_in_new_webview(
        &servo_test,
        url.as_url().clone(),
        target.as_url(),
        Opening::MiddleClick,
    );
    assert_eq!(from_file_page, vec![false]);
    let popup = popup.expect("no new webview");
    let waiting = popup.clone();
    servo_test.spin(move || waiting.page_title().as_deref() != Some("target"));
    server.close();
    target_server.close();
}

/// Allows a navigation to a `file:` address in a frame only when a `file:` page started
/// it, as the browser does, and records the request for each frame: its URL, and whether
/// a `file:` page started it.
#[derive(Default)]
struct FrameDelegate {
    requests: RefCell<Vec<(Url, bool)>>,
}

impl WebViewDelegate for FrameDelegate {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        if request.is_for_main_frame() {
            request.allow();
            return;
        }
        let from_file_page = request.is_from_file_page();
        self.requests
            .borrow_mut()
            .push((request.url.clone(), from_file_page));
        if from_file_page || request.url.scheme() != "file" {
            request.allow();
        } else {
            request.deny();
        }
    }
}

/// A page with a frame named `content` that starts on its first `about:blank` page, and a
/// link to `target` in that frame. The page's title becomes what the frame posts to it.
fn page_with_named_frame(target: &Url) -> String {
    format!(
        "<script>onmessage = event => document.title = event.data</script>\
         <iframe name=content></iframe><a href='{target}' target=content>link</a>"
    )
}

/// Open `page`, run `script` in it once it loads, if there is one, and wait for the first
/// navigation of a frame.
/// Returns the webview and its delegate.
fn navigate_frame(
    servo_test: &ServoTest,
    page: Url,
    script: Option<&str>,
) -> (WebView, Rc<FrameDelegate>) {
    let delegate = Rc::new(FrameDelegate::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(page)
        .build();
    // Without a script, the page's frame navigates while the page loads, and a refused
    // navigation can keep the page from finishing, so only a script waits for the load.
    if let Some(script) = script {
        let loading = webview.clone();
        servo_test.spin(move || loading.load_status() != LoadStatus::Complete);
        let _ = evaluate_javascript(servo_test, webview.clone(), format!("{script}; 0"));
    }
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.requests.borrow().is_empty());
    (webview, delegate)
}

/// A `file:` page can load another file into a frame that still has its first
/// `about:blank` page, with a link that targets the frame or by setting its location.
#[test]
fn test_file_pages_can_load_files_into_new_frames() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let target = LocalFile::new(
        "frame-target.html",
        "<script>parent.postMessage('loaded', '*')</script>",
    );
    let page = LocalFile::new("frame-index.html", &page_with_named_frame(&target.url()));
    for script in [
        "document.querySelector('a').click()".to_owned(),
        format!("frames.content.location = '{}'", target.url()),
    ] {
        let (webview, delegate) = navigate_frame(&servo_test, page.url(), Some(&script));
        assert_eq!(
            delegate.requests.take(),
            vec![(target.url(), true)],
            "{script}"
        );
        servo_test.spin(move || webview.page_title().as_deref() != Some("loaded"));
    }
}

/// A web page's frame that still has its first `about:blank` page is not a `file:` page,
/// and neither is a web page that a `file:` page's frame shows.
#[test]
fn test_web_pages_in_frames_cannot_load_files() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let target = LocalFile::page("frame-secret");

    let (server, url) = make_server(serve_html(page_with_named_frame(&target.url())));
    let (_webview, delegate) = navigate_frame(
        &servo_test,
        url.as_url().clone(),
        Some("document.querySelector('a').click()"),
    );
    assert_eq!(delegate.requests.take(), vec![(target.url(), false)]);
    server.close();

    // The web page in the frame navigates itself to the file.
    let web_page = format!("<script>location = '{}'</script>", target.url());
    let (server, url) = make_server(serve_html(web_page));
    let page = LocalFile::new(
        "frame-web.html",
        &format!("<iframe src='{}'></iframe>", url.as_url()),
    );
    let (_webview, delegate) = navigate_frame(&servo_test, page.url(), None);
    assert_eq!(delegate.requests.take(), vec![(target.url(), false)]);
    server.close();
}

/// The embedder's reload of a `file:` page loads it again after it showed an error page,
/// whose origin is not the file's.
#[test]
fn test_reload_recovers_a_file_page_that_failed() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let page = LocalFile::page("reload");
    std::fs::remove_file(&page.0).unwrap();
    let (webview, delegate) = open(&servo_test, page.url());
    assert_ne!(webview.page_title().as_deref(), Some("secret"));

    std::fs::write(&page.0, "<title>secret</title>").unwrap();
    delegate.allow.set(true);
    webview.reload();
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 2);
    assert_eq!(webview.page_title().as_deref(), Some("secret"));
}

/// The user's reload also recovers a `file:` page that another `file:` page navigated to.
#[test]
fn test_reload_recovers_a_file_page_that_a_file_page_navigated_to() {
    let servo_test =
        servo_test(|preferences| preferences.network_file_urls_from_web_enabled = false);
    let target = LocalFile::page("reload-target");
    std::fs::remove_file(&target.0).unwrap();
    let opener = LocalFile::new("reload-opener.html", "<title>opener</title>");
    let (webview, delegate) = open(&servo_test, opener.url());
    assert_eq!(webview.page_title().as_deref(), Some("opener"));

    delegate.allow.set(true);
    let script = format!("location = '{}'; 0", target.url());
    let _ = evaluate_javascript(&servo_test, webview.clone(), script);
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 2);
    assert_ne!(webview.page_title().as_deref(), Some("secret"));

    std::fs::write(&target.0, "<title>secret</title>").unwrap();
    webview.reload();
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 3);
    assert_eq!(webview.page_title().as_deref(), Some("secret"));
}

/// A web page that navigates to a `file:` page gets an error page, and neither the user's
/// reload of that page nor a return to it in the history opens the file.
#[test]
fn test_reload_does_not_open_a_file_that_a_web_page_navigated_to() {
    let servo_test = servo_test(|preferences| {
        preferences.network_file_urls_from_web_enabled = false;
        // Discard every other history entry, so that going back loads the page again.
        preferences.session_history_max_length = 0;
    });
    let file = LocalFile::page("reload-from-web");
    let (server, url) = make_server(serve_html("<title>web</title>".to_owned()));
    let (other_server, other_url) = make_server(serve_html("<title>other</title>".to_owned()));
    let (webview, delegate) = open(&servo_test, url.as_url().clone());

    delegate.allow.set(true);
    let script = format!("location = '{}'; 0", file.url());
    let _ = evaluate_javascript(&servo_test, webview.clone(), script);
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 2);
    assert_ne!(webview.page_title().as_deref(), Some("secret"));

    webview.reload();
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 3);
    assert_ne!(webview.page_title().as_deref(), Some("secret"));

    webview.load(other_url.as_url().clone());
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 4);
    assert_eq!(webview.page_title().as_deref(), Some("other"));
    webview.go_back(1);
    let waiting = delegate.clone();
    servo_test.spin(move || waiting.loads.get() < 5);
    assert_ne!(webview.page_title().as_deref(), Some("secret"));
    assert_ne!(webview.page_title().as_deref(), Some("other"));

    server.close();
    other_server.close();
}

/// Web pages can load `file:` images unless that is turned off.
#[test]
fn test_file_urls_load_by_default() {
    let servo_test = servo_test(|_| {});
    let page = LocalFile::page("enabled");
    let (webview, _delegate) = open(&servo_test, page.url());
    assert_eq!(webview.page_title().as_deref(), Some("secret"));
    let image = LocalFile::image("enabled");
    assert_eq!(
        web_page_images_loaded(&servo_test, &image),
        JSValue::Number(1.0)
    );
}

/// Whether the page shown for an invalid certificate has a button to accept it, and
/// whether it contains the token that the button needs.
fn certificate_button(servo_test: &ServoTest, webview: &WebView) -> (JSValue, JSValue) {
    let evaluate = |script| evaluate_javascript(servo_test, webview.clone(), script).unwrap();
    (
        evaluate("document.getElementById('allow').style.display !== 'none'"),
        evaluate("/allowcert\\?[0-9a-f]{32}'/.test(document.documentElement.innerHTML)"),
    )
}

const PRESENT: (JSValue, JSValue) = (JSValue::Boolean(true), JSValue::Boolean(true));
const ABSENT: (JSValue, JSValue) = (JSValue::Boolean(false), JSValue::Boolean(false));

/// Start a server with a self-signed certificate. Returns its address as a local host and
/// as a public one.
fn untrusted_site() -> (Server, Url, Url) {
    let (server, url) = make_ssl_server(serve_html("<title>site</title>".to_owned()));
    let mut local = url.as_url().clone();
    local.set_scheme("https").unwrap();
    local.set_host(Some("localhost")).unwrap();
    let mut public = local.clone();
    public.set_host(Some("www.example.com")).unwrap();
    replace_host_table(HashMap::from([(
        "www.example.com".to_owned(),
        "127.0.0.1".parse().unwrap(),
    )]));
    (server, local, public)
}

/// Start a server with another self-signed certificate. Returns its address as a local host
/// and as a public one.
fn other_untrusted_site() -> (Server, Url, Url) {
    let (server, url) =
        make_ssl_server_with_other_certificate(serve_html("<title>other</title>".to_owned()));
    let mut local = url.as_url().clone();
    local.set_scheme("https").unwrap();
    local.set_host(Some("localhost")).unwrap();
    let mut public = local.clone();
    public.set_host(Some("www.example.com")).unwrap();
    (server, local, public)
}

#[test]
fn test_certificate_errors_can_be_overridden_by_default() {
    let servo_test = servo_test(|_| {});
    let (server, local, public) = untrusted_site();
    for url in [local, public] {
        let (webview, _delegate) = open(&servo_test, url);
        assert_eq!(certificate_button(&servo_test, &webview), PRESENT);
    }
    server.close();
}

#[test]
fn test_certificate_error_override_can_be_disabled() {
    let servo_test = servo_test(|preferences| {
        preferences.network_certificate_error_override_enabled = false;
    });
    let (server, local, public) = untrusted_site();
    for url in [local, public] {
        let (webview, _delegate) = open(&servo_test, url);
        assert_eq!(certificate_button(&servo_test, &webview), ABSENT);
    }
    server.close();
}

/// Read the token that accepts the certificate from the page for an invalid certificate in
/// `webview`.
fn token(servo_test: &ServoTest, webview: &WebView) -> String {
    assert_eq!(certificate_button(servo_test, webview), PRESENT);
    let script = "document.documentElement.innerHTML.match(/allowcert\\?([0-9a-f]{32})'/)[1]";
    match evaluate_javascript(servo_test, webview.clone(), script) {
        Ok(JSValue::String(token)) => token,
        other => panic!("no token: {other:?}"),
    }
}

/// Read the token from the page for an invalid certificate at `url`.
fn token_for(servo_test: &ServoTest, url: Url) -> String {
    let (webview, _delegate) = open(servo_test, url);
    token(servo_test, &webview)
}

/// From the page open in `webview`, ask the engine to accept a certificate with `token`.
/// Returns whether the engine accepted it.
fn send_allowcert(servo_test: &ServoTest, webview: &WebView, token: &str) -> bool {
    let script = format!(
        "document.title = 'sending';
        {{
            let xhr = new XMLHttpRequest();
            xhr.open('POST', 'chrome:allowcert?{token}');
            xhr.onload = () => document.title = 'accepted';
            xhr.onerror = () => document.title = 'refused';
            xhr.send();
        }}
        0"
    );
    let _ = evaluate_javascript(servo_test, webview.clone(), script);
    let waiting = webview.clone();
    servo_test.spin(move || waiting.page_title().as_deref() == Some("sending"));
    webview.page_title().as_deref() == Some("accepted")
}

/// The page for an invalid certificate holds the token that accepts it. The token works
/// once, from that page, and the certificate is then valid for the host.
#[test]
fn test_a_token_accepts_a_certificate_once() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    {
        let (webview, _delegate) = open(&servo_test, local.clone());
        let once = token(&servo_test, &webview);
        assert!(send_allowcert(&servo_test, &webview, &once));
        assert!(!send_allowcert(&servo_test, &webview, &once));
    }

    let (webview, _delegate) = open(&servo_test, local);
    assert_eq!(webview.page_title().as_deref(), Some("site"));
    server.close();
}

/// The token for one host's certificate can't accept it from the page for another host.
#[test]
fn test_a_page_cannot_accept_a_certificate_for_another_host() {
    let servo_test = servo_test(|_| {});
    let (server, local, public) = untrusted_site();
    {
        let token = token_for(&servo_test, local.clone());
        let (webview, _delegate) = open(&servo_test, public.clone());
        assert!(!send_allowcert(&servo_test, &webview, &token));
    }

    for url in [local, public] {
        let (webview, _delegate) = open(&servo_test, url);
        assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    }
    server.close();
}

/// Anyone on the network can serve an `http:` page for a host, so it can't accept a
/// certificate for that host, even with the token.
#[test]
fn test_an_http_page_cannot_accept_a_certificate() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    let (http_server, http_url) = make_server(serve_html("<title>http</title>".to_owned()));
    {
        let token = token_for(&servo_test, local.clone());
        let mut http_url = http_url.as_url().clone();
        http_url.set_host(Some("localhost")).unwrap();
        let (webview, _delegate) = open(&servo_test, http_url);
        assert!(!send_allowcert(&servo_test, &webview, &token));
    }

    let (webview, _delegate) = open(&servo_test, local);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    http_server.close();
    server.close();
}

/// A page can only accept a certificate that its own host presented and that failed
/// verification: not one that failed for another host, even with that certificate's token.
#[test]
fn test_a_page_can_only_accept_a_certificate_that_failed() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    let (other_server, other_local, other_public) = other_untrusted_site();
    {
        // The other certificate failed for another host only.
        let other_token = token_for(&servo_test, other_public);
        let (webview, _delegate) = open(&servo_test, local);
        assert!(!send_allowcert(&servo_test, &webview, &other_token));
    }

    let (webview, _delegate) = open(&servo_test, other_local);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    other_server.close();
    server.close();
}

/// From the page open in `webview`, send many `chrome:allowcert` requests with `query`,
/// whose bodies never end, and wait until every one has failed.
fn send_endless_allowcerts(servo_test: &ServoTest, webview: &WebView, query: &str) {
    let script = format!(
        "document.title = 'sending';
        {{
        let failed = 0;
        for (let i = 0; i < 64; i++) {{
            let body = new ReadableStream({{ pull() {{ return new Promise(() => {{}}); }} }});
            fetch('chrome:allowcert{query}', {{ method: 'POST', body, duplex: 'half' }})
                .catch(() => {{ if (++failed == 64) {{ document.title = 'refused'; }} }});
        }}
        }}
        0"
    );
    assert_eq!(
        evaluate_javascript(servo_test, webview.clone(), script),
        Ok(JSValue::Number(0.0))
    );
    let waiting = webview.clone();
    servo_test.spin(move || waiting.page_title().as_deref() != Some("refused"));
}

/// A page's request to `chrome:allowcert` without a token fails like one for any unknown
/// scheme, and the engine never reads its body, so a body that never ends can't stall other
/// loads. That holds for an `https:` page of a host that a certificate failed for, which is
/// not the page for that error and so has no token.
#[test]
fn test_another_page_cannot_stall_the_network_with_allowcert() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    let (other_server, other_local, _other_public) = other_untrusted_site();
    let (http_server, http_url) = make_server(serve_html("<title>http</title>".to_owned()));
    // A page of the host, with a certificate that the user accepted.
    let (page, _page_delegate) = open(&servo_test, other_local.clone());
    let accepted = token(&servo_test, &page);
    assert!(send_allowcert(&servo_test, &page, &accepted));
    let (page, _page_delegate) = open(&servo_test, other_local);
    assert_eq!(page.page_title().as_deref(), Some("other"));
    // Another certificate fails for the host.
    let (error_page, _error_delegate) = open(&servo_test, local.clone());
    assert_eq!(
        error_page.page_title().as_deref(),
        Some("Certificate error")
    );

    send_endless_allowcerts(&servo_test, &page, "");
    send_endless_allowcerts(&servo_test, &page, &format!("?{}", "0".repeat(32)));

    let (other, _other_delegate) = open(&servo_test, http_url.as_url().clone());
    assert_eq!(other.page_title().as_deref(), Some("http"));
    let error_token = token(&servo_test, &error_page);
    assert!(send_allowcert(&servo_test, &error_page, &error_token));
    let (other, _other_delegate) = open(&servo_test, local);
    assert_eq!(other.page_title().as_deref(), Some("site"));
    http_server.close();
    other_server.close();
    server.close();
}

/// The page for an invalid certificate never has the engine wait for a body either: its
/// requests without the token fail, and with it, the body is not read.
#[test]
fn test_the_page_for_an_invalid_certificate_cannot_stall_the_network() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    let (http_server, http_url) = make_server(serve_html("<title>http</title>".to_owned()));
    let (webview, _delegate) = open(&servo_test, local.clone());
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    send_endless_allowcerts(&servo_test, &webview, "");

    let (other, _other_delegate) = open(&servo_test, http_url.as_url().clone());
    assert_eq!(other.page_title().as_deref(), Some("http"));
    let (other, _other_delegate) = open(&servo_test, local.clone());
    assert_eq!(other.page_title().as_deref(), Some("Certificate error"));

    // With the token, the certificate is accepted without waiting for the body.
    let other_token = token(&servo_test, &other);
    let script = format!(
        "let body = new ReadableStream({{ pull() {{ return new Promise(() => {{}}); }} }});
        fetch('chrome:allowcert?{other_token}', {{ method: 'POST', body, duplex: 'half' }})
            .then(() => document.title = 'accepted');
        0"
    );
    let _ = evaluate_javascript(&servo_test, other.clone(), script);
    let waiting = other.clone();
    servo_test.spin(move || waiting.page_title().as_deref() != Some("accepted"));
    let (other, _other_delegate) = open(&servo_test, local);
    assert_eq!(other.page_title().as_deref(), Some("site"));
    http_server.close();
    server.close();
}

/// The page for an invalid certificate keeps the fragment of the address that failed, so
/// that reloading it after accepting the certificate returns to the same place.
#[test]
fn test_the_page_for_an_invalid_certificate_keeps_the_fragment() {
    let servo_test = servo_test(|_| {});
    let (server, mut local, _public) = untrusted_site();
    local.set_fragment(Some("/settings"));
    let (webview, _delegate) = open(&servo_test, local);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    assert_eq!(
        evaluate_javascript(&servo_test, webview.clone(), "location.hash"),
        Ok(JSValue::String("#/settings".to_owned()))
    );
    server.close();
}

/// The engine finds the certificate that failed for an IPv6 address, which a URI writes in
/// brackets, so the page for it can accept it.
#[test]
fn test_an_ipv6_address_has_the_certificate_button() {
    let servo_test = servo_test(|_| {});
    let (server, mut local, _public) = untrusted_site();
    local.set_host(Some("[::1]")).unwrap();
    let (webview, _delegate) = open(&servo_test, local);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    assert_eq!(certificate_button(&servo_test, &webview), PRESENT);
    server.close();
}

/// When enforced TLS upgrades an address to `https:`, the page for its invalid certificate is
/// the `https:` site's, so it can accept the certificate. Enforced TLS is the user's own
/// setting, not the site's HSTS, so it leaves the button.
#[test]
fn test_the_page_for_an_address_upgraded_by_enforced_tls_can_accept_its_certificate() {
    // With its default, `network_enforce_tls_other_ports`, enforced TLS upgrades the test
    // server's port too.
    let servo_test = servo_test(|preferences| preferences.network_enforce_tls_enabled = true);
    let (server, _local, public) = untrusted_site();
    // A public name that no HSTS list has.
    replace_host_table(HashMap::from([(
        "upgraded.example".to_owned(),
        "127.0.0.1".parse().unwrap(),
    )]));
    let mut http = public.clone();
    http.set_scheme("http").unwrap();
    http.set_host(Some("upgraded.example")).unwrap();
    let (webview, _delegate) = open(&servo_test, http);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    assert_eq!(
        webview.url().map(|url| url.scheme().to_owned()).as_deref(),
        Some("https")
    );
    assert_eq!(certificate_button(&servo_test, &webview), PRESENT);
    server.close();
}

/// A host on the HSTS preload list fails hard on a certificate error, with no way to accept
/// the certificate (RFC 6797, section 12.1), even when its address was upgraded to `https:`.
#[test]
fn test_the_page_for_an_hsts_preloaded_host_cannot_accept_its_certificate() {
    let servo_test = servo_test(|_| {});
    let (server, _local, public) = untrusted_site();
    // The HSTS preload list names `servo.org`, so it upgrades that host on any port.
    replace_host_table(HashMap::from([(
        "servo.org".to_owned(),
        "127.0.0.1".parse().unwrap(),
    )]));
    let mut https = public.clone();
    https.set_host(Some("servo.org")).unwrap();
    let mut http = https.clone();
    http.set_scheme("http").unwrap();
    for url in [https, http] {
        let (webview, _delegate) = open(&servo_test, url);
        assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
        assert_eq!(certificate_button(&servo_test, &webview), ABSENT);
    }
    server.close();
}

/// A connection whose certificate the user accepted has an error, so its
/// `Strict-Transport-Security` header is ignored (RFC 6797, section 8.1). Otherwise the host
/// would join the HSTS list, and its certificate would stop working.
#[test]
fn test_an_accepted_certificate_does_not_teach_hsts() {
    let servo_test = servo_test(|_| {});
    let (server, url) = make_ssl_server(|_, response| {
        response
            .headers_mut()
            .insert("Content-Type", HeaderValue::from_static("text/html"));
        response.headers_mut().insert(
            "Strict-Transport-Security",
            HeaderValue::from_static("max-age=31536000"),
        );
        *response.body_mut() = make_body(b"<title>site</title>".to_vec());
    });
    let mut local = url.as_url().clone();
    local.set_scheme("https").unwrap();
    local.set_host(Some("localhost")).unwrap();
    {
        let (webview, _delegate) = open(&servo_test, local.clone());
        let token = token(&servo_test, &webview);
        assert!(send_allowcert(&servo_test, &webview, &token));
    }
    for _ in 0..2 {
        let (webview, _delegate) = open(&servo_test, local.clone());
        assert_eq!(webview.page_title().as_deref(), Some("site"));
    }
    server.close();
}

/// A page's own request to a host whose certificate fails, such as `fetch()`, gets the
/// error without a token, and takes back the certificate that failed. The page for a
/// navigation to that host still gets a token of its own, which works, and a guessed one
/// doesn't.
#[test]
fn test_a_pages_own_request_does_not_offer_the_certificate() {
    let servo_test = servo_test(|_| {});
    let (server, local, _public) = untrusted_site();
    let (http_server, http_url) = make_server(serve_html("<title>http</title>".to_owned()));
    let mut http_url = http_url.as_url().clone();
    http_url.set_host(Some("localhost")).unwrap();
    let (page, _page_delegate) = open(&servo_test, http_url);
    let script = format!(
        "document.title = 'fetching';
        fetch('{local}').then(() => document.title = 'loaded', () => document.title = 'failed');
        0"
    );
    let _ = evaluate_javascript(&servo_test, page.clone(), script);
    let waiting = page.clone();
    servo_test.spin(move || waiting.page_title().as_deref() == Some("fetching"));
    assert_eq!(page.page_title().as_deref(), Some("failed"));

    let (webview, _delegate) = open(&servo_test, local.clone());
    assert!(!send_allowcert(&servo_test, &webview, &"0".repeat(32)));
    let real = token(&servo_test, &webview);
    assert!(send_allowcert(&servo_test, &webview, &real));
    let (webview, _delegate) = open(&servo_test, local);
    assert_eq!(webview.page_title().as_deref(), Some("site"));
    http_server.close();
    server.close();
}

/// Accept the certificate of a site as a local host. Then open the same site as a public
/// host, for which it must still be invalid, and return that page's button.
fn button_after_accepting_for_a_local_host(servo_test: &ServoTest) -> (JSValue, JSValue) {
    let (server, local, public) = untrusted_site();
    {
        let (webview, delegate) = open(servo_test, local);
        assert_eq!(certificate_button(servo_test, &webview), PRESENT);
        delegate.allow.set(true);
        let click = "document.getElementById('allow').click(); 0";
        let _ = evaluate_javascript(servo_test, webview.clone(), click);
        let waiting = webview.clone();
        servo_test.spin(move || waiting.page_title().as_deref() != Some("site"));
    }

    let (webview, _delegate) = open(servo_test, public);
    assert_eq!(webview.page_title().as_deref(), Some("Certificate error"));
    let button = certificate_button(servo_test, &webview);
    server.close();
    button
}

#[test]
fn test_certificate_error_override_is_for_one_host() {
    let servo_test = servo_test(|_| {});
    assert_eq!(
        button_after_accepting_for_a_local_host(&servo_test),
        PRESENT
    );
}

#[test]
fn test_certificate_error_override_for_local_hosts_only() {
    let servo_test = servo_test(|preferences| {
        preferences.network_certificate_error_override_enabled = false;
        preferences.network_certificate_error_override_local_enabled = true;
    });
    assert_eq!(button_after_accepting_for_a_local_host(&servo_test), ABSENT);
}
