/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Loads a page headless and reports the errors it raises.
//!
//! This is the measuring tool of `docs/goals/gmail.md`. It opens one
//! [`WebView`] that renders into a [`SoftwareRenderingContext`], loads the URL
//! it is given, keeps the page running for a while after the load completes,
//! and sorts every console message the page produced into categories: syntax
//! errors, calls to APIs that don't exist, other uncaught exceptions, unhandled
//! promise rejections, and messages the page itself logged with
//! `console.error` or `console.warn`.
//!
//! Run it with `scripts/page-errors.sh`, which builds it with the same features
//! as the other scripts. `--help` lists the options. The exit status is 0 when
//! the page loaded and raised no errors, 1 when it raised errors or never
//! finished loading, and 2 when the harness itself failed.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use cookie::{Cookie, Expiration, SameSite};
use dpi::PhysicalSize;
use satellite::paint_api::rendering_context::{RenderingContext, SoftwareRenderingContext};
use satellite::{
    ConsoleLogLevel, EventLoopWaker, LoadStatus, Preferences, RgbaImage, ServoBuilder,
    ServoDelegate, ServoError, WebView, WebViewBuilder, WebViewDelegate,
};
use serde_json::json;
use url::Url;

const USAGE: &str = "\
Usage: page_errors [options] <url>

Load <url> headless and report the errors the page raises.

Options:
      --engine ENGINE      The JavaScript engine: spacey (the default) or
                           spidermonkey
      --cookies FILE       Load cookies from FILE before the page, in the
                           Netscape cookies.txt format that browser extensions
                           export. Use it to load a page signed in
      --user-agent STRING  Send STRING as the User-Agent
      --wait SECONDS       Keep the page running for SECONDS after it has
                           loaded, to catch errors from timers and later
                           requests (default: 10)
      --timeout SECONDS    Give up waiting for the load after SECONDS
                           (default: 120)
      --screenshot FILE    Save a PNG of the page at the end
      --json               Print the report as JSON
      --all-messages       List every message, not only the 20 most frequent
                           of each category
  -h, --help               Print this help

Exit status: 0 if the page loaded with no errors, 1 if it raised errors or did
not finish loading, 2 if the harness failed.";

/// The size of the viewport the page is laid out in.
const VIEWPORT: PhysicalSize<u32> = PhysicalSize {
    width: 1280,
    height: 800,
};

/// How many distinct messages of each category the text report lists without
/// `--all`.
const MESSAGES_PER_CATEGORY: usize = 20;

/// The longest the harness sleeps between turns of the event loop when the
/// engine has not woken it.
const MAX_IDLE_WAIT: Duration = Duration::from_millis(5);

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        },
        Err(message) => {
            eprintln!("page_errors: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        },
    };
    match run(&options) {
        Ok(report) => {
            if options.json {
                println!("{}", report.to_json());
            } else {
                print!("{}", report.to_text(options.all));
            }
            if report.failed() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        },
        Err(message) => {
            eprintln!("page_errors: {message}");
            ExitCode::from(2)
        },
    }
}

/// The JavaScript engine that runs the page's scripts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Engine {
    Spacey,
    SpiderMonkey,
}

impl Engine {
    fn name(self) -> &'static str {
        match self {
            Engine::Spacey => "spacey",
            Engine::SpiderMonkey => "spidermonkey",
        }
    }
}

/// The command-line options.
#[derive(Debug, PartialEq)]
struct Options {
    url: Url,
    engine: Engine,
    cookies: Option<PathBuf>,
    user_agent: Option<String>,
    wait: Duration,
    timeout: Duration,
    screenshot: Option<PathBuf>,
    json: bool,
    all: bool,
}

impl Options {
    /// Parses the arguments. Returns `Ok(None)` when they ask for the help.
    fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Option<Self>, String> {
        let mut url = None;
        let mut engine = Engine::Spacey;
        let mut cookies = None;
        let mut user_agent = None;
        let mut wait = Duration::from_secs(10);
        let mut timeout = Duration::from_secs(120);
        let mut screenshot = None;
        let mut json = false;
        let mut all = false;

        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            // Accept both `--option value` and `--option=value`.
            let (name, inline_value) = match argument.split_once('=') {
                Some((name, value)) if name.starts_with("--") => {
                    (name.to_owned(), Some(value.to_owned()))
                },
                _ => (argument.clone(), None),
            };
            let mut value = |name: &str| {
                inline_value
                    .clone()
                    .or_else(|| arguments.next())
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match name.as_str() {
                "-h" | "--help" => return Ok(None),
                "--engine" => {
                    engine = match value("--engine")?.as_str() {
                        "spacey" => Engine::Spacey,
                        "spidermonkey" => Engine::SpiderMonkey,
                        other => {
                            return Err(format!(
                                "unknown engine {other:?}: use spacey or spidermonkey"
                            ));
                        },
                    }
                },
                "--cookies" => cookies = Some(PathBuf::from(value("--cookies")?)),
                "--user-agent" => user_agent = Some(value("--user-agent")?),
                "--wait" => wait = parse_seconds("--wait", &value("--wait")?)?,
                "--timeout" => timeout = parse_seconds("--timeout", &value("--timeout")?)?,
                "--screenshot" => screenshot = Some(PathBuf::from(value("--screenshot")?)),
                "--json" => json = true,
                "--all-messages" => all = true,
                _ if name.starts_with('-') => return Err(format!("unknown option {name}")),
                _ => {
                    if url.is_some() {
                        return Err(format!("more than one URL given: {argument}"));
                    }
                    url = Some(
                        Url::parse(&argument)
                            .map_err(|error| format!("invalid URL {argument:?}: {error}"))?,
                    );
                },
            }
        }

        let Some(url) = url else {
            return Err("no URL given".into());
        };
        Ok(Some(Options {
            url,
            engine,
            cookies,
            user_agent,
            wait,
            timeout,
            screenshot,
            json,
            all,
        }))
    }
}

fn parse_seconds(option: &str, value: &str) -> Result<Duration, String> {
    value
        .parse::<f64>()
        .ok()
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
        .map(Duration::from_secs_f64)
        .ok_or_else(|| format!("{option} needs a number of seconds, not {value:?}"))
}

/// What a console message says about the page.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Category {
    /// A script that could not be parsed.
    SyntaxError,
    /// An uncaught exception that looks like a call to an API that doesn't
    /// exist, or a read of one, such as `x is not a function`.
    MissingApi,
    /// Any other uncaught exception.
    UncaughtException,
    /// A rejected promise that nothing handled.
    UnhandledRejection,
    /// A message the page logged with `console.error`.
    ConsoleError,
    /// A message the page logged with `console.warn`.
    ConsoleWarning,
}

impl Category {
    const ALL: [Category; 6] = [
        Category::SyntaxError,
        Category::MissingApi,
        Category::UncaughtException,
        Category::UnhandledRejection,
        Category::ConsoleError,
        Category::ConsoleWarning,
    ];

    fn name(self) -> &'static str {
        match self {
            Category::SyntaxError => "syntax_error",
            Category::MissingApi => "missing_api",
            Category::UncaughtException => "uncaught_exception",
            Category::UnhandledRejection => "unhandled_rejection",
            Category::ConsoleError => "console_error",
            Category::ConsoleWarning => "console_warning",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Category::SyntaxError => "Syntax errors",
            Category::MissingApi => "Missing APIs",
            Category::UncaughtException => "Uncaught exceptions",
            Category::UnhandledRejection => "Unhandled promise rejections",
            Category::ConsoleError => "console.error",
            Category::ConsoleWarning => "console.warn",
        }
    }

    /// Whether a message of this category means the page did not run cleanly.
    /// Warnings are reported but don't fail the run.
    fn is_error(self) -> bool {
        self != Category::ConsoleWarning
    }

    /// Sorts a console message, or returns `None` for one that is neither an
    /// error nor a warning.
    ///
    /// The engine reports an uncaught exception as an error that starts with
    /// `Error at <file>:<line>:<column>` (`GlobalScope::report_an_error`), and
    /// an unhandled rejection as one that starts with `Unhandled promise
    /// rejection:`. Anything else at the error level came from the page.
    fn of(level: ConsoleLogLevel, message: &str) -> Option<Category> {
        match level {
            ConsoleLogLevel::Warn => Some(Category::ConsoleWarning),
            ConsoleLogLevel::Error => {
                if message.starts_with("Unhandled promise rejection:") {
                    Some(Category::UnhandledRejection)
                } else if message.starts_with("Error at ") {
                    Some(Category::of_exception(message))
                } else {
                    Some(Category::ConsoleError)
                }
            },
            _ => None,
        }
    }

    fn of_exception(message: &str) -> Category {
        // Spacey names the error type in the message. SpiderMonkey reports
        // only the text of the error, so its syntax errors are recognized by
        // how that text starts.
        const SPIDERMONKEY_SYNTAX_ERRORS: [&str; 8] = [
            "expected ",
            "unexpected token",
            "unexpected end of script",
            "missing ",
            "illegal character",
            "unterminated ",
            "invalid regular expression",
            "redeclaration of ",
        ];
        if message.contains("SyntaxError") {
            return Category::SyntaxError;
        }
        // The text after `Error at <file>:<line>:<column> `.
        let text = message
            .strip_prefix("Error at ")
            .and_then(|rest| rest.split_once(' '))
            .map_or(message, |(_, text)| text);
        if SPIDERMONKEY_SYNTAX_ERRORS
            .iter()
            .any(|pattern| text.starts_with(pattern)) ||
            text.ends_with("is a reserved identifier")
        {
            return Category::SyntaxError;
        }
        const MISSING_API: [&str; 6] = [
            "is not a function",
            "is not a constructor",
            "is not defined",
            "is undefined",
            "of undefined",
            "is not implemented",
        ];
        if MISSING_API.iter().any(|pattern| message.contains(pattern)) {
            Category::MissingApi
        } else {
            Category::UncaughtException
        }
    }
}

/// Every distinct message of one category, with how often it was seen and
/// in which order the categories first appeared.
#[derive(Default)]
struct Messages {
    /// Distinct messages, in the order they were first seen, with their count.
    distinct: Vec<(String, usize)>,
    index: BTreeMap<String, usize>,
}

impl Messages {
    fn add(&mut self, message: String) {
        match self.index.get(&message) {
            Some(&position) => self.distinct[position].1 += 1,
            None => {
                self.index.insert(message.clone(), self.distinct.len());
                self.distinct.push((message, 1));
            },
        }
    }

    fn total(&self) -> usize {
        self.distinct.iter().map(|(_, count)| count).sum()
    }

    /// The messages, most frequent first. Ties keep the order they were first
    /// seen in.
    fn by_frequency(&self) -> Vec<&(String, usize)> {
        let mut messages: Vec<_> = self.distinct.iter().collect();
        messages.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        messages
    }
}

/// What the harness records while the page runs. The delegates of the
/// [`WebView`] and of Servo share it.
#[derive(Default)]
struct Recorder {
    messages: RefCell<BTreeMap<Category, Messages>>,
    load_status: Cell<Option<LoadStatus>>,
    loads_completed: Cell<usize>,
    final_url: RefCell<Option<Url>>,
    title: RefCell<Option<String>>,
    crash: RefCell<Option<String>>,
    engine_errors: RefCell<Vec<String>>,
}

impl Recorder {
    fn record_console_message(&self, level: ConsoleLogLevel, message: String) {
        if let Some(category) = Category::of(level, &message) {
            self.messages
                .borrow_mut()
                .entry(category)
                .or_default()
                .add(message);
        }
    }
}

struct Delegate(Rc<Recorder>);

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        if matches!(status, LoadStatus::Complete | LoadStatus::Stopped) {
            self.0.loads_completed.set(self.0.loads_completed.get() + 1);
        }
        self.0.load_status.set(Some(status));
    }

    fn notify_url_changed(&self, _webview: WebView, url: Url) {
        *self.0.final_url.borrow_mut() = Some(url);
    }

    fn notify_page_title_changed(&self, _webview: WebView, title: Option<String>) {
        *self.0.title.borrow_mut() = title;
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, _backtrace: Option<String>) {
        *self.0.crash.borrow_mut() = Some(reason);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        self.0.record_console_message(level, message);
    }
}

impl ServoDelegate for Delegate {
    fn notify_error(&self, error: ServoError) {
        self.0.engine_errors.borrow_mut().push(format!("{error:?}"));
    }

    fn show_console_message(&self, level: ConsoleLogLevel, message: String) {
        self.0.record_console_message(level, message);
    }
}

/// Wakes the harness thread through a condition variable when the engine has
/// work for the event loop.
#[derive(Clone, Default)]
struct Waker(Arc<(Mutex<bool>, Condvar)>);

impl Waker {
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

/// Loads the page and records what happens.
fn run(options: &Options) -> Result<Report, String> {
    let cookies = match &options.cookies {
        Some(path) => read_cookies(path)?,
        None => Vec::new(),
    };

    let rendering_context = Rc::new(
        SoftwareRenderingContext::new(VIEWPORT)
            .map_err(|error| format!("could not create a rendering context: {error:?}"))?,
    );
    rendering_context
        .make_current()
        .map_err(|error| format!("could not make the rendering context current: {error:?}"))?;

    let mut preferences = Preferences {
        js_spacey_enabled: options.engine == Engine::Spacey,
        ..Preferences::default()
    };
    if let Some(user_agent) = &options.user_agent {
        preferences.user_agent = user_agent.clone();
    }
    let user_agent = preferences.user_agent.clone();

    let waker = Waker::default();
    let servo = ServoBuilder::default()
        .preferences(preferences)
        .event_loop_waker(Box::new(waker.clone()))
        .build();
    let recorder = Rc::new(Recorder::default());
    let delegate = Rc::new(Delegate(recorder.clone()));
    servo.set_delegate(delegate.clone());

    for (url, cookie) in cookies {
        servo
            .site_data_manager()
            .set_cookie_for_url(url, cookie, None);
    }

    let start = Instant::now();
    let webview = WebViewBuilder::new(&servo, rendering_context)
        .delegate(delegate)
        .url(options.url.clone())
        .build();

    let spin_until = |deadline: Instant, done: &dyn Fn() -> bool| {
        while Instant::now() < deadline && !done() && recorder.crash.borrow().is_none() {
            servo.spin_event_loop();
            waker.wait();
        }
    };

    // Wait for the first load to finish, then let the page run.
    spin_until(start + options.timeout, &|| {
        recorder.loads_completed.get() > 0
    });
    let load_time = start.elapsed();
    let loaded = recorder.loads_completed.get() > 0;
    if loaded {
        spin_until(Instant::now() + options.wait, &|| false);
    }

    let screenshot_error = match &options.screenshot {
        Some(path) if recorder.crash.borrow().is_none() => {
            let result = Rc::new(RefCell::new(None));
            let callback_result = result.clone();
            webview.take_screenshot(None, move |image| {
                *callback_result.borrow_mut() = Some(image);
            });
            spin_until(Instant::now() + Duration::from_secs(30), &|| {
                result.borrow().is_some()
            });
            let image = result.borrow_mut().take();
            match image {
                Some(Ok(image)) => save_png(&image, path).err(),
                Some(Err(error)) => Some(format!("the screenshot failed: {error:?}")),
                None => Some("the screenshot timed out".to_owned()),
            }
        },
        _ => None,
    };

    let report = Report {
        url: options.url.clone(),
        final_url: recorder
            .final_url
            .borrow()
            .clone()
            .or_else(|| webview.url()),
        title: recorder.title.borrow().clone(),
        engine: options.engine,
        user_agent,
        loaded,
        load_status: recorder.load_status.get(),
        load_time,
        run_time: start.elapsed(),
        crash: recorder.crash.borrow().clone(),
        engine_errors: recorder.engine_errors.borrow().clone(),
        screenshot_error,
        messages: recorder.messages.take(),
    };

    drop(webview);
    drop(servo);
    Ok(report)
}

fn save_png(image: &RgbaImage, path: &Path) -> Result<(), String> {
    image
        .save(path)
        .map_err(|error| format!("could not save {}: {error}", path.display()))
}

/// Reads cookies in the Netscape `cookies.txt` format: one cookie per line,
/// with seven tab-separated fields (domain, whether subdomains match, path,
/// whether it needs HTTPS, expiry as a Unix time, name and value). A line that
/// starts with `#HttpOnly_` is an HTTP-only cookie. Other lines that start with
/// `#` are comments.
///
/// Returns each cookie with the URL to set it for.
fn read_cookies(path: &Path) -> Result<Vec<(Url, Cookie<'static>)>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    parse_cookies(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn parse_cookies(text: &str) -> Result<Vec<(Url, Cookie<'static>)>, String> {
    let mut cookies = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim_end_matches('\r');
        let (line, http_only) = match line.strip_prefix("#HttpOnly_") {
            Some(rest) => (rest, true),
            None => (line, false),
        };
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let [
            domain,
            include_subdomains,
            path,
            secure,
            expires,
            name,
            value,
        ] = fields[..]
        else {
            return Err(format!(
                "line {line_number} has {} fields, not 7",
                fields.len()
            ));
        };
        let host = domain.trim_start_matches('.');
        if host.is_empty() {
            return Err(format!("line {line_number} has no domain"));
        }
        let secure = secure.eq_ignore_ascii_case("TRUE");
        let scheme = if secure { "https" } else { "http" };
        let path = if path.starts_with('/') { path } else { "/" };
        let url = Url::parse(&format!("{scheme}://{host}{path}"))
            .map_err(|error| format!("line {line_number} has an invalid domain: {error}"))?;

        let mut cookie = Cookie::new(name.to_owned(), value.to_owned());
        cookie.set_path(path.to_owned());
        cookie.set_secure(secure);
        cookie.set_http_only(http_only);
        // A host-only cookie has no Domain attribute.
        if include_subdomains.eq_ignore_ascii_case("TRUE") {
            cookie.set_domain(host.to_owned());
        }
        // Browsers export SameSite=None cookies, which need Secure, from
        // third-party contexts. Lax is what a first-party load needs.
        cookie.set_same_site(if secure {
            SameSite::None
        } else {
            SameSite::Lax
        });
        let expires: i64 = expires
            .trim()
            .parse()
            .map_err(|_| format!("line {line_number} has an invalid expiry {expires:?}"))?;
        // An expiry of 0 marks a session cookie.
        if expires > 0 {
            let expires = cookie::time::OffsetDateTime::from_unix_timestamp(expires)
                .map_err(|error| format!("line {line_number} has an invalid expiry: {error}"))?;
            cookie.set_expires(Expiration::DateTime(expires));
        }
        cookies.push((url, cookie));
    }
    Ok(cookies)
}

/// The result of one run.
struct Report {
    url: Url,
    final_url: Option<Url>,
    title: Option<String>,
    engine: Engine,
    user_agent: String,
    loaded: bool,
    load_status: Option<LoadStatus>,
    load_time: Duration,
    run_time: Duration,
    crash: Option<String>,
    engine_errors: Vec<String>,
    screenshot_error: Option<String>,
    messages: BTreeMap<Category, Messages>,
}

impl Report {
    fn count(&self, category: Category) -> usize {
        self.messages.get(&category).map_or(0, Messages::total)
    }

    fn error_count(&self) -> usize {
        Category::ALL
            .into_iter()
            .filter(|category| category.is_error())
            .map(|category| self.count(category))
            .sum()
    }

    /// Whether the run counts as a failure: the page did not finish loading,
    /// crashed, or raised errors.
    fn failed(&self) -> bool {
        !self.loaded || self.crash.is_some() || self.error_count() > 0
    }

    fn to_text(&self, all: bool) -> String {
        let mut text = String::new();
        let final_url = self
            .final_url
            .as_ref()
            .map_or("(none)".to_owned(), Url::to_string);
        let _ = writeln!(text, "URL:        {}", self.url);
        let _ = writeln!(text, "Final URL:  {final_url}");
        let _ = writeln!(
            text,
            "Title:      {}",
            self.title.as_deref().unwrap_or("(none)")
        );
        let _ = writeln!(text, "Engine:     {}", self.engine.name());
        let _ = writeln!(text, "User agent: {}", self.user_agent);
        if self.loaded {
            let _ = writeln!(text, "Loaded in:  {:.1}s", self.load_time.as_secs_f64());
        } else {
            let _ = writeln!(
                text,
                "Loaded:     no, gave up after {:.1}s (last status: {:?})",
                self.load_time.as_secs_f64(),
                self.load_status
            );
        }
        let _ = writeln!(text, "Ran for:    {:.1}s", self.run_time.as_secs_f64());
        if let Some(reason) = &self.crash {
            let _ = writeln!(text, "CRASHED:    {reason}");
        }
        for error in &self.engine_errors {
            let _ = writeln!(text, "Engine error: {error}");
        }
        if let Some(error) = &self.screenshot_error {
            let _ = writeln!(text, "Screenshot: {error}");
        }

        let _ = writeln!(text);
        for category in Category::ALL {
            let _ = writeln!(text, "{:<30} {:>6}", category.title(), self.count(category));
        }

        for category in Category::ALL {
            let Some(messages) = self.messages.get(&category) else {
                continue;
            };
            let _ = writeln!(
                text,
                "\n== {} ({} total, {} distinct) ==",
                category.title(),
                messages.total(),
                messages.distinct.len()
            );
            let listed = messages.by_frequency();
            let shown = if all {
                listed.len()
            } else {
                listed.len().min(MESSAGES_PER_CATEGORY)
            };
            for (message, count) in &listed[..shown] {
                let _ = writeln!(text, "{count:>6}x {}", one_line(message));
            }
            if shown < listed.len() {
                let _ = writeln!(
                    text,
                    "        ... and {} more (use --all-messages)",
                    listed.len() - shown
                );
            }
        }

        let _ = writeln!(
            text,
            "\nResult: {}",
            if self.failed() { "FAIL" } else { "PASS" }
        );
        text
    }

    fn to_json(&self) -> String {
        let messages: serde_json::Map<_, _> = Category::ALL
            .into_iter()
            .map(|category| {
                let list: Vec<_> = self
                    .messages
                    .get(&category)
                    .map(|messages| {
                        messages
                            .by_frequency()
                            .into_iter()
                            .map(|(message, count)| json!({"message": message, "count": count}))
                            .collect()
                    })
                    .unwrap_or_default();
                (category.name().to_owned(), json!(list))
            })
            .collect();
        let counts: serde_json::Map<_, _> = Category::ALL
            .into_iter()
            .map(|category| (category.name().to_owned(), json!(self.count(category))))
            .collect();
        let report = json!({
            "url": self.url.as_str(),
            "final_url": self.final_url.as_ref().map(Url::as_str),
            "title": self.title,
            "engine": self.engine.name(),
            "user_agent": self.user_agent,
            "loaded": self.loaded,
            "load_status": self.load_status.map(|status| format!("{status:?}")),
            "load_seconds": self.load_time.as_secs_f64(),
            "run_seconds": self.run_time.as_secs_f64(),
            "crash": self.crash,
            "engine_errors": self.engine_errors,
            "screenshot_error": self.screenshot_error,
            "counts": counts,
            "messages": messages,
            "passed": !self.failed(),
        });
        serde_json::to_string_pretty(&report).unwrap_or_else(|error| format!("{error}"))
    }
}

/// Keeps a message on one line of the text report.
fn one_line(message: &str) -> String {
    const LIMIT: usize = 300;
    let line = message.replace(['\n', '\r'], " ");
    match line.char_indices().nth(LIMIT) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Option<Options>, String> {
        Options::parse(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn options_have_defaults() {
        let options = parse(&["https://example.com/"]).unwrap().unwrap();
        assert_eq!(options.url.as_str(), "https://example.com/");
        assert_eq!(options.engine, Engine::Spacey);
        assert_eq!(options.wait, Duration::from_secs(10));
        assert_eq!(options.timeout, Duration::from_secs(120));
        assert!(!options.json);
    }

    #[test]
    fn options_take_values_in_both_forms() {
        let options = parse(&[
            "--engine",
            "spidermonkey",
            "--wait=2.5",
            "--user-agent=Test/1",
            "--json",
            "https://example.com/",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(options.engine, Engine::SpiderMonkey);
        assert_eq!(options.wait, Duration::from_millis(2500));
        assert_eq!(options.user_agent.as_deref(), Some("Test/1"));
        assert!(options.json);
    }

    #[test]
    fn options_reject_bad_input() {
        assert!(parse(&[]).is_err());
        assert!(parse(&["--engine", "v8", "https://example.com/"]).is_err());
        assert!(parse(&["--wait", "-1", "https://example.com/"]).is_err());
        assert!(parse(&["--wait"]).is_err());
        assert!(parse(&["--nope", "https://example.com/"]).is_err());
        assert!(parse(&["https://a.example/", "https://b.example/"]).is_err());
        assert!(parse(&["not a url"]).is_err());
        assert_eq!(parse(&["--help"]), Ok(None));
    }

    #[test]
    fn categories_of_messages() {
        let error = ConsoleLogLevel::Error;
        let cases = [
            (
                "Error at https://a/x.js:1:5 SyntaxError: Unexpected token",
                Category::SyntaxError,
            ),
            (
                "Error at https://a/x.js:1:0 SyntaxError: expected expression",
                Category::SyntaxError,
            ),
            (
                "Error at https://a/x.js:5:9 expected expression, got ';'",
                Category::SyntaxError,
            ),
            (
                "Error at https://a/x.js:5:9 missing ) after argument list",
                Category::SyntaxError,
            ),
            (
                "Error at https://a/x.js:5:9 await is a reserved identifier",
                Category::SyntaxError,
            ),
            (
                "Error at https://a/x.js:4:24 can't access property \"request\", navigator.locks is undefined",
                Category::MissingApi,
            ),
            (
                "Error at https://a/x.js:3:1 TypeError: navigator.locks is undefined",
                Category::MissingApi,
            ),
            (
                "Error at https://a/x.js:3:1 TypeError: window.requestIdleCallback is not a function",
                Category::MissingApi,
            ),
            (
                "Error at https://a/x.js:0:0 ReferenceError: document is not defined",
                Category::MissingApi,
            ),
            (
                "Error at https://a/x.js:0:0 TypeError: Cannot read property 'x' of undefined",
                Category::MissingApi,
            ),
            (
                "Error at https://a/x.js:9:9 Error: something broke",
                Category::UncaughtException,
            ),
            (
                "Unhandled promise rejection: TypeError: x is not a function",
                Category::UnhandledRejection,
            ),
            ("Failed to load the thread list", Category::ConsoleError),
        ];
        for (message, category) in cases {
            assert_eq!(Category::of(error, message), Some(category), "{message}");
        }
        assert_eq!(
            Category::of(ConsoleLogLevel::Warn, "deprecated"),
            Some(Category::ConsoleWarning)
        );
        assert_eq!(Category::of(ConsoleLogLevel::Log, "hello"), None);
        assert_eq!(Category::of(ConsoleLogLevel::Info, "Error at x"), None);
    }

    #[test]
    fn messages_are_counted_and_sorted_by_frequency() {
        let mut messages = Messages::default();
        for message in ["a", "b", "b", "c", "b", "c"] {
            messages.add(message.to_owned());
        }
        assert_eq!(messages.total(), 6);
        let sorted: Vec<_> = messages
            .by_frequency()
            .into_iter()
            .map(|(message, count)| (message.as_str(), *count))
            .collect();
        assert_eq!(sorted, [("b", 3), ("c", 2), ("a", 1)]);
    }

    #[test]
    fn cookies_txt_is_parsed() {
        let text = "# Netscape HTTP Cookie File\n\
                    \n\
                    .google.com\tTRUE\t/\tTRUE\t1893456000\tSID\tabc\n\
                    #HttpOnly_mail.google.com\tFALSE\t/mail\tTRUE\t0\tOSID\tdef\r\n\
                    example.com\tFALSE\t/\tFALSE\t0\tplain\tghi\n";
        let cookies = parse_cookies(text).unwrap();
        assert_eq!(cookies.len(), 3);

        let (url, cookie) = &cookies[0];
        assert_eq!(url.as_str(), "https://google.com/");
        assert_eq!((cookie.name(), cookie.value()), ("SID", "abc"));
        assert_eq!(cookie.domain(), Some("google.com"));
        assert_eq!(cookie.secure(), Some(true));
        assert_eq!(cookie.http_only(), Some(false));
        assert!(cookie.expires_datetime().is_some());

        let (url, cookie) = &cookies[1];
        assert_eq!(url.as_str(), "https://mail.google.com/mail");
        assert_eq!(cookie.domain(), None);
        assert_eq!(cookie.path(), Some("/mail"));
        assert_eq!(cookie.http_only(), Some(true));
        assert!(cookie.expires().is_none());

        let (url, cookie) = &cookies[2];
        assert_eq!(url.as_str(), "http://example.com/");
        assert_eq!(cookie.same_site(), Some(SameSite::Lax));
    }

    #[test]
    fn cookies_txt_errors_name_the_line() {
        let error = parse_cookies("# header\nexample.com\tFALSE\t/\n").unwrap_err();
        assert!(error.contains("line 2"), "{error}");
        let error = parse_cookies("example.com\tFALSE\t/\tFALSE\tsoon\tname\tvalue\n").unwrap_err();
        assert!(error.contains("expiry"), "{error}");
    }

    #[test]
    fn long_messages_are_cut_to_one_line() {
        assert_eq!(one_line("a\nb"), "a b");
        let long = "x".repeat(400);
        assert_eq!(one_line(&long).chars().count(), 301);
    }
}
