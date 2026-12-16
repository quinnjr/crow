/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A spike of an egui browser chrome for Satellite on Windows, macOS and Linux.
//!
//! One window, one webview per tab, and a toolbar with back, forward, reload
//! and a location bar. The tabs run across the top or down the left side. The
//! active webview renders into an offscreen framebuffer that egui blits into
//! the area below and beside the chrome.
//!
//! On Windows the engine renders through ANGLE, whose `libEGL.dll` and
//! `libGLESv2.dll` are built by `mozangle` into its build directory,
//! `target/debug/build/mozangle-*/out/` (or `target/release/...`). They must be next to
//! `satellite-chrome.exe` to run it directly; `cargo run` finds them without that.

// Release builds on Windows are GUI programs, without a console window, so their
// startup errors are not shown. Debug builds keep the console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod chrome;
#[cfg(feature = "dev-tools")]
mod devtools;
mod edition;
mod keyutils;
mod report;
mod tabs;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::rc::Rc;
use std::time::Instant;

use euclid::Scale;
use log::warn;
use satellite::{
    Cursor, DevicePoint, EventLoopWaker, InputEvent, KeyState, KeyboardEvent, LoadStatus,
    MouseButton, MouseButtonAction, MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent,
    NavigationRequest, OffscreenRenderingContext, RenderingContext, Servo, ServoBuilder, WebView,
    WebViewBuilder, WebViewDelegate, WheelDelta, WheelEvent, WheelMode, WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorIcon, Window, WindowId};

use crate::chrome::{Chrome, ChromeCommand};
use crate::edition::Edition;
use crate::keyutils::{keyboard_event_from_winit, keyboard_modifiers_from_winit_modifiers};

const DEFAULT_URL: &str = "https://servo.org";

/// The distance, in device pixels, that one line of a line-based wheel event scrolls.
const LINE_HEIGHT: f32 = 76.0;

fn main() -> Result<(), Box<dyn Error>> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| "Failed to install the rustls crypto provider")?;

    let initial_url = match std::env::args().nth(1) {
        Some(input) => Edition::CURRENT
            .parse_location(&input)
            .map_err(|refusal| refusal.message())?,
        None => Url::parse(DEFAULT_URL)?,
    };

    let event_loop = EventLoop::<WakerEvent>::with_user_event().build()?;
    let mut app = App::Initial {
        waker: Waker(event_loop.create_proxy()),
        initial_url,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// What the engine tells the chrome about the webview. The chrome reads this when it draws.
#[derive(Default)]
pub(crate) struct PageState {
    pub url: Option<Url>,
    pub title: Option<String>,
    pub load_status: Option<LoadStatus>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub status_text: Option<String>,
    #[cfg(feature = "dev-tools")]
    pub console: devtools::ConsoleLog,
}

struct Delegate {
    window: Rc<Window>,
    page: Rc<RefCell<PageState>>,
    /// Whether this delegate's tab is the one on screen.
    active: Rc<Cell<bool>>,
    /// Whether the mouse is over the page, shared by every tab.
    pointer_in_webview: Rc<Cell<bool>>,
}

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, _: WebView) {
        if self.active.get() {
            self.window.request_redraw();
        }
    }

    fn notify_url_changed(&self, _: WebView, url: Url) {
        self.page.borrow_mut().url = Some(url);
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.page.borrow_mut().title = title.filter(|title| !title.is_empty());
        self.window.request_redraw();
    }

    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        self.page.borrow_mut().status_text = status;
        self.window.request_redraw();
    }

    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        self.page.borrow_mut().load_status = Some(status);
        self.window.request_redraw();
    }

    fn notify_history_changed(&self, _: WebView, entries: Vec<Url>, current: usize) {
        let mut page = self.page.borrow_mut();
        page.can_go_back = current > 0;
        page.can_go_forward = current + 1 < entries.len();
        drop(page);
        self.window.request_redraw();
    }

    fn request_navigation(&self, webview: WebView, request: NavigationRequest) {
        let allowed = Edition::CURRENT.allows_page_to_navigate(
            webview.url().as_ref(),
            &request.url,
            request.is_for_main_frame(),
            request.is_from_file_page(),
        );
        if allowed {
            request.allow();
        } else {
            warn!(
                "Stopped a page from opening a {} address",
                request.url.scheme()
            );
            request.deny();
        }
    }

    #[cfg(feature = "dev-tools")]
    fn show_console_message(&self, _: WebView, level: satellite::ConsoleLogLevel, message: String) {
        self.page.borrow_mut().console.push_message(level, message);
        self.window.request_redraw();
    }

    fn notify_cursor_changed(&self, _: WebView, cursor: Cursor) {
        // A background tab, or a late change after the mouse moved onto the chrome,
        // must not override the cursor egui chose.
        if !self.active.get() || !self.pointer_in_webview.get() {
            return;
        }
        let Some(icon) = winit_cursor(cursor) else {
            self.window.set_cursor_visible(false);
            return;
        };
        self.window.set_cursor(icon);
        self.window.set_cursor_visible(true);
    }
}

struct Tab {
    webview: WebView,
    webview_context: Rc<OffscreenRenderingContext>,
    page: Rc<RefCell<PageState>>,
    active: Rc<Cell<bool>>,
}

/// The fields are dropped in order, so the order matters on shutdown: the tabs (and
/// with the last webview, the engine) go first, then the chrome, which needs the
/// window's GL context, and the window last, so that its surface outlives both.
struct Running {
    servo: Servo,
    tabs: Vec<Tab>,
    active: usize,
    chrome: Chrome,
    window_context: Rc<WindowRenderingContext>,
    modifiers: Cell<ModifiersState>,
    /// The last cursor position, in device pixels relative to the window.
    cursor: Cell<PhysicalPosition<f64>>,
    /// Whether the last mouse event went to the webview, so that it can be told when
    /// the mouse leaves it for the toolbar or the tabs.
    pointer_in_webview: Rc<Cell<bool>>,
    /// The mouse buttons pressed in the webview. While any is down, the webview
    /// keeps getting mouse events, even over the chrome, so that drags end there.
    buttons_down_in_webview: RefCell<HashSet<winit::event::MouseButton>>,
    /// The keys whose key-down went to the webview, so that their key-up goes there
    /// too, wherever keyboard focus is by then.
    keys_down_in_webview: RefCell<HashMap<PhysicalKey, KeyboardEvent>>,
    /// Dropped last. See the note on the struct.
    window: Rc<Window>,
}

enum App {
    Initial { waker: Waker, initial_url: Url },
    Running(Box<Running>),
    Exiting,
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let App::Initial { waker, initial_url } = self else {
            return;
        };
        match Running::new(event_loop, waker.clone(), initial_url.clone()) {
            Ok(running) => *self = App::Running(Box::new(running)),
            Err(error) => {
                eprintln!("Failed to start Satellite: {error}");
                *self = App::Exiting;
                event_loop.exit();
            },
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: WakerEvent) {
        if let App::Running(running) = self {
            running.servo.spin_event_loop();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let App::Running(running) = self else {
            return;
        };
        // Redraw when egui's repaint delay runs out, and sleep until then otherwise.
        match running.chrome.take_repaint_deadline(Instant::now()) {
            (true, _) => {
                running.window.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            },
            (false, Some(when)) => event_loop.set_control_flow(ControlFlow::WaitUntil(when)),
            (false, None) => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let App::Running(running) = self else {
            return;
        };
        running.servo.spin_event_loop();
        if matches!(event, WindowEvent::CloseRequested) {
            // Drop the webviews, engine and chrome while the window still exists. The
            // field order of `Running` makes the window go last.
            *self = App::Exiting;
            event_loop.exit();
            return;
        }
        running.handle_window_event(event);
    }
}

impl Running {
    fn new(
        event_loop: &ActiveEventLoop,
        waker: Waker,
        initial_url: Url,
    ) -> Result<Self, Box<dyn Error>> {
        let window = Rc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title(Edition::CURRENT.name())
                    .with_inner_size(LogicalSize::new(1024.0, 768.0)),
            )?,
        );
        let display_handle = event_loop.display_handle()?;
        let window_handle = window.window_handle()?;
        let window_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                .map_err(|error| {
                    format!("Could not create a GL context for the window: {error:?}")
                })?,
        );
        window_context.make_current().map_err(|error| {
            format!("Could not make the window's GL context current: {error:?}")
        })?;

        let servo = ServoBuilder::default()
            .preferences(Edition::CURRENT.preferences())
            .event_loop_waker(Box::new(waker))
            .build();
        servo.setup_logging();
        #[cfg(feature = "dev-tools")]
        let devtools = devtools::DevTools::new(&servo, window.clone());

        // The webview starts the size of the whole window. The chrome shrinks it to the
        // area below the toolbar on its first frame.
        let pointer_in_webview = Rc::new(Cell::new(false));
        let tab = new_tab(
            &servo,
            &window,
            &window_context,
            &pointer_in_webview,
            initial_url.clone(),
            window.inner_size(),
        );
        activate(&tab);

        let chrome = Chrome::new(
            event_loop,
            &window,
            window_context.clone(),
            initial_url,
            #[cfg(feature = "dev-tools")]
            devtools,
        );

        Ok(Self {
            window,
            servo,
            window_context,
            tabs: vec![tab],
            active: 0,
            chrome,
            modifiers: Cell::new(ModifiersState::empty()),
            cursor: Cell::new(PhysicalPosition::new(0.0, 0.0)),
            pointer_in_webview,
            buttons_down_in_webview: Default::default(),
            keys_down_in_webview: Default::default(),
        })
    }

    fn handle_window_event(&mut self, event: WindowEvent) {
        // The keyboard goes to the page unless the location bar has focus, so egui only
        // sees keys meant for it. Otherwise egui would take Tab to move its own focus.
        if matches!(event, WindowEvent::KeyboardInput { .. }) {
            self.handle_key(&event);
            return;
        }

        let response = self.chrome.on_window_event(&self.window, &event);
        // egui asks for a repaint after every redraw. Honouring that would redraw in a
        // loop, so later frames come from its repaint deadline instead.
        if response.repaint && event != WindowEvent::RedrawRequested {
            self.window.request_redraw();
        }

        match event {
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(size) => {
                self.window_context.resize(size);
                self.window.request_redraw();
            },
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                for tab in &self.tabs {
                    tab.webview
                        .set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                }
                self.window.request_redraw();
            },
            WindowEvent::Focused(focused) => {
                if !focused {
                    // Releases that happen while another window has focus may never
                    // arrive, so release everything the page has down now.
                    self.release_captured_input();
                    // A drag skips `CursorLeft`, so if the mouse ended outside the page,
                    // tell the page now that the drag is over.
                    if !self.cursor_is_over_page() {
                        self.notify_mouse_left_webview();
                    }
                }
                self.active_webview().set_focused(focused);
            },
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers.set(modifiers.state()),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor.set(position);
                let dragging = !self.buttons_down_in_webview.borrow().is_empty();
                let point = match self.webview_point() {
                    Some(point) if !response.consumed => Some(point),
                    _ if dragging => Some(self.relative_point()),
                    _ => None,
                };
                match point {
                    Some(point) => {
                        self.pointer_in_webview.set(true);
                        self.active_webview()
                            .notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                                point.into(),
                            )));
                    },
                    None => self.notify_mouse_left_webview(),
                }
            },
            WindowEvent::CursorLeft { .. } => {
                if self.buttons_down_in_webview.borrow().is_empty() {
                    self.notify_mouse_left_webview();
                }
            },
            WindowEvent::MouseInput { state, button, .. } => {
                let point = match state {
                    // Whether the press is in the page comes from the cursor position,
                    // not `response.consumed`: egui judges that from where the pointer
                    // was at the last frame, which is stale when the mouse has just moved
                    // from the chrome into the page.
                    ElementState::Pressed => {
                        let Some(point) = self.webview_point() else {
                            return;
                        };
                        self.buttons_down_in_webview.borrow_mut().insert(button);
                        point
                    },
                    // A release goes to the page if the press did, wherever the mouse is.
                    ElementState::Released => {
                        if !self.buttons_down_in_webview.borrow_mut().remove(&button) {
                            return;
                        }
                        self.relative_point()
                    },
                };
                let action = match state {
                    ElementState::Pressed => MouseButtonAction::Down,
                    ElementState::Released => MouseButtonAction::Up,
                };
                self.active_webview()
                    .notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                        action,
                        servo_mouse_button(button),
                        point.into(),
                    )));
                if self.buttons_down_in_webview.borrow().is_empty() && !self.cursor_is_over_page() {
                    self.notify_mouse_left_webview();
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let Some(point) = self.webview_point() else {
                    return;
                };
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        ((x * LINE_HEIGHT) as f64, (y * LINE_HEIGHT) as f64)
                    },
                    MouseScrollDelta::PixelDelta(delta) => (delta.x, delta.y),
                };
                let delta = WheelDelta {
                    x,
                    y,
                    z: 0.0,
                    mode: WheelMode::DeltaPixel,
                };
                self.active_webview()
                    .notify_input_event(InputEvent::Wheel(WheelEvent::new(
                        delta,
                        point.into(),
                        keyboard_modifiers_from_winit_modifiers(self.modifiers.get()),
                    )));
            },
            _ => {},
        }
    }

    fn handle_key(&mut self, window_event: &WindowEvent) {
        let WindowEvent::KeyboardInput {
            event,
            is_synthetic,
            ..
        } = window_event
        else {
            return;
        };
        // winit makes up presses for keys held when the window gains focus; drop those.
        // Its made-up releases, for keys held when it loses focus, must still go through.
        if *is_synthetic && event.state == ElementState::Pressed {
            return;
        }
        let pressed = event.state == ElementState::Pressed;

        // A key-up goes wherever its key-down went.
        if !pressed &&
            self.keys_down_in_webview
                .borrow_mut()
                .remove(&event.physical_key)
                .is_some()
        {
            let event = keyboard_event_from_winit(event, self.modifiers.get());
            self.active_webview()
                .notify_input_event(InputEvent::Keyboard(event));
            return;
        }

        if pressed && is_focus_location_shortcut(event, self.modifiers.get()) {
            self.chrome.focus_location();
            self.window.request_redraw();
            return;
        }

        #[cfg(feature = "dev-tools")]
        if pressed && devtools::is_console_shortcut(event) {
            self.chrome.toggle_console();
            self.window.request_redraw();
            return;
        }

        if self.chrome.has_keyboard_focus() || !pressed {
            let response = self.chrome.on_window_event(&self.window, window_event);
            if response.repaint {
                self.window.request_redraw();
            }
            return;
        }

        let key_down = keyboard_event_from_winit(event, self.modifiers.get());
        self.keys_down_in_webview
            .borrow_mut()
            .insert(event.physical_key, key_down.clone());
        self.active_webview()
            .notify_input_event(InputEvent::Keyboard(key_down));
    }

    fn active_webview(&self) -> WebView {
        self.tabs[self.active].webview.clone()
    }

    /// The cursor position relative to the webview, which is outside it when the
    /// cursor is over the chrome.
    fn relative_point(&self) -> DevicePoint {
        let cursor = self.cursor.get();
        let origin = self.chrome.content_rect_in_device_pixels().min;
        DevicePoint::new(cursor.x as f32 - origin.x, cursor.y as f32 - origin.y)
    }

    /// The cursor position relative to the webview, or `None` if it is over the chrome.
    fn webview_point(&self) -> Option<DevicePoint> {
        let point = self.relative_point();
        let size = self.chrome.content_rect_in_device_pixels().size();
        (point.x >= 0.0 && point.y >= 0.0 && point.x < size.x && point.y < size.y).then_some(point)
    }

    /// Whether the cursor is over the page: inside the window, and not over the chrome.
    fn cursor_is_over_page(&self) -> bool {
        let cursor = self.cursor.get();
        let size = self.window.inner_size();
        self.webview_point().is_some() &&
            cursor.x < size.width as f64 &&
            cursor.y < size.height as f64
    }

    fn notify_mouse_left_webview(&self) {
        if self.pointer_in_webview.replace(false) {
            // egui only sets the cursor when its own choice changes, so put back the
            // default it assumes, in case the page changed it.
            self.window.set_cursor(CursorIcon::Default);
            self.window.set_cursor_visible(true);
            self.active_webview()
                .notify_input_event(InputEvent::MouseLeftViewport(MouseLeftViewportEvent {
                    focus_moving_to_another_iframe: false,
                }));
        }
    }

    fn redraw(&mut self) {
        self.sync_window_title();

        let tabs: Vec<tabs::TabInfo> = self
            .tabs
            .iter()
            .map(|tab| {
                let page = tab.page.borrow();
                tabs::TabInfo {
                    title: tab_title(&page),
                }
            })
            .collect();
        let active = self.active;
        let commands = {
            let page = self.tabs[active].page.borrow();
            self.chrome.update(
                &self.window,
                &self.tabs[active].webview,
                &self.tabs[active].webview_context,
                &page,
                &tabs,
                active,
            )
        };

        // Paint before carrying out commands: a command can close the active tab,
        // dropping the framebuffer this frame's paint callback reads from.
        self.chrome.paint(&self.window);

        for command in commands {
            match command {
                ChromeCommand::Back => {
                    self.active_webview().go_back(1);
                },
                ChromeCommand::Forward => {
                    self.active_webview().go_forward(1);
                },
                ChromeCommand::Reload => self.active_webview().reload(),
                ChromeCommand::Load(url) => self.active_webview().load(url),
                ChromeCommand::FocusWebView => self.active_webview().set_focused(true),
                ChromeCommand::ReportPage(url) => self.report_page(&url),
                ChromeCommand::NewTab => {
                    self.add_tab(blank_url());
                    self.chrome.focus_location();
                },
                ChromeCommand::CloseTab(index) => self.close_tab(index),
                ChromeCommand::SelectTab(index) => self.select_tab(index),
                #[cfg(feature = "dev-tools")]
                ChromeCommand::DevTools(action) => {
                    let tab = &self.tabs[self.active];
                    devtools::perform(action, &tab.webview, &tab.page, &self.window);
                },
            }
        }
        self.sync_window_title();
    }

    fn sync_window_title(&self) {
        let page = self.tabs[self.active].page.borrow();
        let title = match page.title.as_deref() {
            Some(title) => format!("{title} - {}", Edition::CURRENT.name()),
            None => Edition::CURRENT.name().to_owned(),
        };
        drop(page);
        self.window.set_title(&title);
    }

    /// Open a GitHub issue form for a page that doesn't work. It opens in the system's
    /// browser, where the user is more likely to be signed in to GitHub and which doesn't
    /// depend on the engine being reported, or in a new tab if there is none.
    fn report_page(&mut self, page: &Url) {
        let Some(issue) = report::issue_url(page) else {
            return;
        };
        if let Err(error) = webbrowser::open(issue.as_str()) {
            warn!("Could not open the system's browser, using a tab instead: {error}");
            self.chrome.reset_location();
            self.add_tab(issue);
        }
    }

    fn add_tab(&mut self, url: Url) {
        let tab = new_tab(
            &self.servo,
            &self.window,
            &self.window_context,
            &self.pointer_in_webview,
            url,
            self.window.inner_size(),
        );
        self.tabs.push(tab);
        self.select_tab(self.tabs.len() - 1);
    }

    fn close_tab(&mut self, index: usize) {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return;
        }
        if index == self.active {
            self.switch_away_from_active_tab();
        }
        self.tabs.remove(index);
        if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = index.min(self.tabs.len() - 1);
            activate(&self.tabs[self.active]);
        }
        self.window.request_redraw();
    }

    fn select_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        self.switch_away_from_active_tab();
        self.active = index;
        activate(&self.tabs[index]);
        self.window.request_redraw();
    }

    /// Send the page a release for every mouse button and key it saw pressed and
    /// has not seen released, so that it doesn't think they are still held.
    fn release_captured_input(&self) {
        let webview = self.active_webview();
        let point = self.relative_point();
        let buttons: Vec<_> = self.buttons_down_in_webview.borrow_mut().drain().collect();
        for button in buttons {
            webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                MouseButtonAction::Up,
                servo_mouse_button(button),
                point.into(),
            )));
        }
        let keys: Vec<_> = self.keys_down_in_webview.borrow_mut().drain().collect();
        for (_, mut key_down) in keys {
            key_down.event.state = KeyState::Up;
            key_down.event.repeat = false;
            webview.notify_input_event(InputEvent::Keyboard(key_down));
        }
    }

    /// Hide the active tab, and end any mouse or keyboard state the page had.
    fn switch_away_from_active_tab(&mut self) {
        self.release_captured_input();
        self.notify_mouse_left_webview();
        let tab = &self.tabs[self.active];
        tab.active.set(false);
        tab.webview.set_focused(false);
        tab.webview.hide();
    }
}

/// Put a tab on screen and give it keyboard focus.
fn activate(tab: &Tab) {
    tab.active.set(true);
    tab.webview.show();
    tab.webview.set_focused(true);
}

/// Ctrl+L or Alt+D (Cmd+L on macOS) moves focus to the location bar.
fn is_focus_location_shortcut(event: &winit::event::KeyEvent, modifiers: ModifiersState) -> bool {
    let command = if cfg!(target_os = "macos") {
        modifiers.super_key()
    } else {
        modifiers.control_key()
    };
    let only = |held: bool| held && (modifiers - ModifiersState::SHIFT).bits().count_ones() == 1;
    // Match the letter the layout produces, not the key's position, so the shortcut
    // follows the layout.
    let is = |letter: &str| matches!(&event.logical_key, Key::Character(c) if c.eq_ignore_ascii_case(letter));
    (only(command) && is("l")) ||
        (!cfg!(target_os = "macos") && only(modifiers.alt_key()) && is("d"))
}

fn blank_url() -> Url {
    Url::parse("about:blank").expect("about:blank is a URL")
}

fn tab_title(page: &PageState) -> String {
    page.title
        .clone()
        .or_else(|| page.url.as_ref().and_then(Url::host_str).map(str::to_owned))
        .unwrap_or_else(|| "New Tab".to_owned())
}

fn new_tab(
    servo: &Servo,
    window: &Rc<Window>,
    window_context: &Rc<WindowRenderingContext>,
    pointer_in_webview: &Rc<Cell<bool>>,
    url: Url,
    size: PhysicalSize<u32>,
) -> Tab {
    let webview_context = Rc::new(window_context.offscreen_context(size));
    let page = Rc::new(RefCell::new(PageState::default()));
    let active = Rc::new(Cell::new(false));
    let delegate = Rc::new(Delegate {
        window: window.clone(),
        page: page.clone(),
        active: active.clone(),
        pointer_in_webview: pointer_in_webview.clone(),
    });
    let webview = WebViewBuilder::new(servo, webview_context.clone())
        .url(url)
        .hidpi_scale_factor(Scale::new(window.scale_factor() as f32))
        .delegate(delegate)
        .build();
    // Tabs start hidden. `activate` shows the one on screen.
    webview.hide();
    Tab {
        webview,
        webview_context,
        page,
        active,
    }
}

fn servo_mouse_button(button: winit::event::MouseButton) -> MouseButton {
    match button {
        winit::event::MouseButton::Left => MouseButton::Primary,
        winit::event::MouseButton::Middle => MouseButton::Auxiliary,
        winit::event::MouseButton::Right => MouseButton::Secondary,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(value) => MouseButton::Other(value),
    }
}

/// The winit cursor for a CSS cursor, or `None` to hide the cursor.
fn winit_cursor(cursor: Cursor) -> Option<CursorIcon> {
    Some(match cursor {
        Cursor::None => return None,
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::ContextMenu => CursorIcon::ContextMenu,
        Cursor::Help => CursorIcon::Help,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Text => CursorIcon::Text,
        Cursor::VerticalText => CursorIcon::VerticalText,
        Cursor::Alias => CursorIcon::Alias,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Move => CursorIcon::Move,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::EResize => CursorIcon::EResize,
        Cursor::NResize => CursorIcon::NResize,
        Cursor::NeResize => CursorIcon::NeResize,
        Cursor::NwResize => CursorIcon::NwResize,
        Cursor::SResize => CursorIcon::SResize,
        Cursor::SeResize => CursorIcon::SeResize,
        Cursor::SwResize => CursorIcon::SwResize,
        Cursor::WResize => CursorIcon::WResize,
        Cursor::EwResize => CursorIcon::EwResize,
        Cursor::NsResize => CursorIcon::NsResize,
        Cursor::NeswResize => CursorIcon::NeswResize,
        Cursor::NwseResize => CursorIcon::NwseResize,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::RowResize => CursorIcon::RowResize,
        Cursor::AllScroll => CursorIcon::AllScroll,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
    })
}

#[derive(Clone)]
struct Waker(EventLoopProxy<WakerEvent>);

#[derive(Debug)]
struct WakerEvent;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        if let Err(error) = self.0.send_event(WakerEvent) {
            warn!("Failed to wake the event loop: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_titles() {
        assert_eq!(tab_title(&PageState::default()), "New Tab");
        assert_eq!(
            tab_title(&PageState {
                url: Some(Url::parse("https://example.com/a").unwrap()),
                ..Default::default()
            }),
            "example.com"
        );
        assert_eq!(
            tab_title(&PageState {
                title: Some("Example".to_owned()),
                ..Default::default()
            }),
            "Example"
        );
    }

    #[test]
    fn new_tabs_start_blank() {
        assert_eq!(blank_url().as_str(), "about:blank");
    }
}
