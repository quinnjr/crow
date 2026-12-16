/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The egui toolbar and tab strip, and the compositing of the active webview
//! into the window.

use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use egui::{Key, LayerId, PaintCallback, Panel};
use egui_glow::{CallbackFn, EguiGlow};
use egui_winit::EventResponse;
use euclid::{Point2D, Rect, Size2D};
use satellite::{
    LoadStatus, OffscreenRenderingContext, RenderingContext, WebView, WindowRenderingContext,
};
use url::Url;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

#[cfg(feature = "dev-tools")]
use crate::devtools::{self, DevTools};
use crate::edition::Edition;
use crate::tabs::{self, Placement, TabInfo};
use crate::{PageState, report};

/// The egui id of the location bar.
const LOCATION_ID: &str = "location";

/// When egui next wants to be redrawn, as set by its repaint callback.
type RepaintDeadline = Arc<Mutex<Option<Instant>>>;

/// Something the user asked for in the chrome, for the app to carry out.
pub(crate) enum ChromeCommand {
    Back,
    Forward,
    Reload,
    Load(Url),
    /// Report that the page at this URL doesn't work.
    ReportPage(Url),
    FocusWebView,
    NewTab,
    CloseTab(usize),
    SelectTab(usize),
    #[cfg(feature = "dev-tools")]
    DevTools(devtools::Action),
}

pub(crate) struct Chrome {
    window_context: Rc<WindowRenderingContext>,
    egui: EguiGlow,
    /// The text in the location bar.
    location: String,
    /// Whether the user has edited the location bar since the page last changed its URL.
    location_dirty: bool,
    /// Where the tabs sit.
    tab_placement: Placement,
    /// Why the last address was refused, until it is dismissed or the user tries again.
    refusal: Option<&'static str>,
    /// The webview's place in the window in logical pixels, as of the last update.
    content_rect: egui::Rect,
    #[cfg(feature = "dev-tools")]
    devtools: DevTools,
    /// When egui next asked to be redrawn, for animations and the text cursor blink.
    repaint_deadline: RepaintDeadline,
}

impl Chrome {
    pub(crate) fn new(
        event_loop: &ActiveEventLoop,
        window: &Window,
        window_context: Rc<WindowRenderingContext>,
        initial_url: Url,
        #[cfg(feature = "dev-tools")] devtools: DevTools,
    ) -> Self {
        if let Err(error) = window_context.make_current() {
            log::warn!("Could not make the window's GL context current: {error:?}");
        }
        let egui = EguiGlow::new(event_loop, window_context.glow_gl_api(), None, None, false);
        egui.egui_ctx.options_mut(|options| {
            // Ctrl+Plus and Ctrl+Minus should zoom the page, not the chrome.
            options.zoom_with_keyboard = false;
            options.fallback_theme = egui::Theme::Light;
        });
        // egui asks for a repaint after a delay for things like the text cursor blink.
        // Keep the earliest deadline, so the app can wait for it instead of redrawing in
        // a loop.
        let repaint_deadline = RepaintDeadline::default();
        let deadline = repaint_deadline.clone();
        egui.egui_ctx.set_request_repaint_callback(move |info| {
            let Some(when) = Instant::now().checked_add(info.delay) else {
                return;
            };
            let mut deadline = deadline.lock().unwrap_or_else(PoisonError::into_inner);
            if deadline.is_none_or(|current| when < current) {
                *deadline = Some(when);
            }
        });
        window.set_visible(true);

        Self {
            window_context,
            egui,
            location: initial_url.to_string(),
            location_dirty: false,
            tab_placement: Placement::initial(),
            refusal: None,
            content_rect: egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::splat(f32::INFINITY),
            ),
            #[cfg(feature = "dev-tools")]
            devtools,
            repaint_deadline,
        }
    }

    pub(crate) fn on_window_event(
        &mut self,
        window: &Window,
        event: &WindowEvent,
    ) -> EventResponse {
        self.egui.on_window_event(window, event)
    }

    /// Whether a text field of the chrome has keyboard focus. Keys go to the page
    /// otherwise.
    pub(crate) fn has_keyboard_focus(&self) -> bool {
        self.egui.egui_ctx.memory(|memory| {
            let focused = memory.has_focus(egui::Id::unique(LOCATION_ID));
            #[cfg(feature = "dev-tools")]
            let focused = focused || memory.has_focus(devtools::input_id());
            focused
        })
    }

    #[cfg(feature = "dev-tools")]
    pub(crate) fn toggle_console(&mut self) {
        self.devtools.toggle_console(&self.egui.egui_ctx);
    }

    /// Move keyboard focus to the location bar and select its text.
    pub(crate) fn focus_location(&mut self) {
        let id = egui::Id::unique(LOCATION_ID);
        self.egui
            .egui_ctx
            .memory_mut(|memory| memory.request_focus(id));
        select_all(&self.egui.egui_ctx, id, &self.location);
    }

    /// Drop what the user typed in the location bar, so that it shows the page's URL.
    pub(crate) fn reset_location(&mut self) {
        self.location_dirty = false;
        self.location.clear();
    }

    /// Take egui's next repaint deadline. Returns whether it has passed, and when it
    /// falls otherwise.
    pub(crate) fn take_repaint_deadline(&self, now: Instant) -> (bool, Option<Instant>) {
        let mut deadline = self
            .repaint_deadline
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match *deadline {
            Some(when) if when <= now => {
                *deadline = None;
                (true, None)
            },
            when => (false, when),
        }
    }

    /// The webview's place in the window, in device pixels.
    pub(crate) fn content_rect_in_device_pixels(&self) -> egui::Rect {
        self.content_rect * self.egui.egui_ctx.pixels_per_point()
    }

    /// Lay out the chrome, size and paint the active webview, and queue it to be
    /// drawn below the toolbar and beside the tabs. Returns what the user asked for.
    pub(crate) fn update(
        &mut self,
        window: &Window,
        webview: &WebView,
        webview_context: &Rc<OffscreenRenderingContext>,
        page: &PageState,
        tabs: &[TabInfo],
        active: usize,
    ) -> Vec<ChromeCommand> {
        if let Err(error) = self.window_context.make_current() {
            log::warn!("Could not make the window's GL context current: {error:?}");
        }

        if !self.location_dirty &&
            let Some(url) = &page.url
        {
            self.location = if url.as_str() == "about:blank" {
                String::new()
            } else {
                url.to_string()
            };
        }

        let mut commands = Vec::new();
        let Self {
            egui,
            location,
            location_dirty,
            tab_placement,
            refusal,
            content_rect,
            #[cfg(feature = "dev-tools")]
            devtools,
            ..
        } = self;

        egui.run(window, |ctx| {
            let frame = egui::Frame::default()
                .fill(ctx.global_style().visuals.window_fill)
                .inner_margin(4.0);

            let action = match *tab_placement {
                Placement::Top => {
                    Panel::top("top-tabs")
                        .frame(frame)
                        .show(ctx, |ui| tabs::bar(ui, tabs, active, Placement::Top))
                        .inner
                },
                Placement::Side => {
                    Panel::left("side-tabs")
                        .resizable(false)
                        .exact_size(200.0)
                        .frame(frame)
                        .show(ctx, |ui| tabs::bar(ui, tabs, active, Placement::Side))
                        .inner
                },
            };
            if let Some(action) = action {
                let changes_tab = match action {
                    tabs::Action::Select(index) => index != active,
                    tabs::Action::Close(index) => index == active,
                    tabs::Action::New => true,
                };
                if changes_tab {
                    *location_dirty = false;
                    *refusal = None;
                    location.clear();
                }
                match action {
                    tabs::Action::Select(index) => {
                        commands.push(ChromeCommand::SelectTab(index));
                    },
                    tabs::Action::Close(index) => {
                        commands.push(ChromeCommand::CloseTab(index));
                    },
                    tabs::Action::New => commands.push(ChromeCommand::NewTab),
                }
            }

            Panel::top("toolbar").frame(frame).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(page.can_go_back, toolbar_button("⏴"))
                        .on_hover_text("Back")
                        .clicked()
                    {
                        *location_dirty = false;
                        commands.push(ChromeCommand::Back);
                    }
                    if ui
                        .add_enabled(page.can_go_forward, toolbar_button("⏵"))
                        .on_hover_text("Forward")
                        .clicked()
                    {
                        *location_dirty = false;
                        commands.push(ChromeCommand::Forward);
                    }
                    let loading = matches!(
                        page.load_status,
                        Some(LoadStatus::Started | LoadStatus::HeadParsed)
                    );
                    let reload = ui
                        .add_enabled(!loading, toolbar_button("↻"))
                        .on_hover_text("Reload");
                    if reload.clicked() {
                        *location_dirty = false;
                        commands.push(ChromeCommand::Reload);
                    }

                    let (label, hint) = match *tab_placement {
                        Placement::Top => ("Side tabs", "Show the tabs down the left side"),
                        Placement::Side => ("Top tabs", "Show the tabs across the top"),
                    };
                    if ui.add(toolbar_button(label)).on_hover_text(hint).clicked() {
                        *tab_placement = tab_placement.other();
                    }

                    let report = ui
                        .add_enabled(
                            report::can_report(page.url.as_ref()),
                            toolbar_button("Report"),
                        )
                        .on_hover_text("Report that this page doesn't work, as a GitHub issue")
                        .on_disabled_hover_text("Only web pages can be reported");
                    if report.clicked() &&
                        let Some(url) = &page.url
                    {
                        commands.push(ChromeCommand::ReportPage(url.clone()));
                    }

                    match page.url.as_ref().map(Url::scheme) {
                        Some("http") => {
                            ui.label("Not secure").on_hover_text(
                                "Others on this network could read or change what you do on \
                                 this page.",
                            );
                        },
                        Some("file") => {
                            ui.label("File, not a website").on_hover_text(
                                "This page is a file on this computer. Don't type passwords \
                                 into it: pages that arrive by email are often fake.",
                            );
                        },
                        _ => {},
                    }

                    let location_id = egui::Id::unique(LOCATION_ID);
                    let location_field = ui.add_sized(
                        ui.available_size(),
                        egui::TextEdit::singleline(location)
                            .id(location_id)
                            .hint_text("Enter address"),
                    );
                    if location_field.changed() {
                        *location_dirty = true;
                        *refusal = None;
                    }
                    if location_field.clicked() && location_field.gained_focus() {
                        select_all(ui.ctx(), location_id, location);
                    }
                    if location_field.lost_focus() &&
                        ui.input(|input| input.key_pressed(Key::Enter))
                    {
                        match Edition::CURRENT.parse_location(location) {
                            Ok(url) => {
                                *location_dirty = false;
                                *refusal = None;
                                commands.push(ChromeCommand::Load(url));
                                commands.push(ChromeCommand::FocusWebView);
                            },
                            Err(error) => *refusal = Some(error.message()),
                        }
                    }
                });
            });

            if let Some(message) = *refusal {
                Panel::top("refusal").frame(frame).show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(message);
                        if ui.button("OK").clicked() {
                            *refusal = None;
                        }
                    });
                });
            }

            #[cfg(feature = "dev-tools")]
            if let Some(action) = devtools.show(ctx, frame, &page.console) {
                commands.push(ChromeCommand::DevTools(action));
            }

            // Everything that is left is the webview.
            let webview_rect = ctx.available_rect_before_wrap();
            *content_rect = webview_rect;
            let pixels_per_point = ctx.pixels_per_point();
            let size = PhysicalSize::new(
                (webview_rect.width() * pixels_per_point).round().max(1.0) as u32,
                (webview_rect.height() * pixels_per_point).round().max(1.0) as u32,
            );
            let current = webview.size();
            if current.width as u32 != size.width || current.height as u32 != size.height {
                webview.resize(size);
            }

            if let Some(status_text) = &page.status_text {
                egui::Tooltip::always_open(
                    ctx.clone(),
                    LayerId::new(egui::Order::Tooltip, egui::Id::unique("status")),
                    egui::Id::unique("status"),
                    webview_rect.left_bottom(),
                )
                .show(|ui| ui.add(egui::Label::new(status_text.clone()).extend()));
            }

            // Paint the page into its offscreen framebuffer, then have egui copy it
            // into the window under the chrome.
            webview.paint();
            if let Some(render_to_parent) = webview_context.render_to_parent_callback() {
                ctx.layer_painter(LayerId::background()).add(PaintCallback {
                    rect: webview_rect,
                    callback: Arc::new(CallbackFn::new(move |info, painter| {
                        let clip = info.viewport_in_pixels();
                        let rect_in_parent = Rect::new(
                            Point2D::new(clip.left_px, clip.from_bottom_px),
                            Size2D::new(clip.width_px, clip.height_px),
                        );
                        render_to_parent(painter.gl(), rect_in_parent)
                    })),
                });
            }
        });

        commands
    }

    /// Draw the last update to the window.
    pub(crate) fn paint(&mut self, window: &Window) {
        if let Err(error) = self.window_context.make_current() {
            log::warn!("Could not make the window's GL context current: {error:?}");
        }
        self.window_context.prepare_for_rendering();
        self.egui.paint(window);
        self.window_context.present();
    }
}

impl Drop for Chrome {
    fn drop(&mut self) {
        let _ = self.window_context.make_current();
        self.egui.destroy();
    }
}

/// Select all the text in a text field.
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(text.chars().count()),
        )));
        state.store(ctx, id);
    }
}

fn toolbar_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text)
        .frame(false)
        .min_size(egui::vec2(24.0, 24.0))
}
