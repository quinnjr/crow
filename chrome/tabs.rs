/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The browser tab strip, across the top or down the left side.

use egui::{Button, Response, ScrollArea, Ui};

/// Where the tabs sit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    Top,
    Side,
}

impl Placement {
    /// Read the starting placement from `SATELLITE_TABS=side`, for trying both
    /// layouts without clicking.
    pub(crate) fn initial() -> Self {
        match std::env::var("SATELLITE_TABS").as_deref() {
            Ok("side" | "vertical") => Self::Side,
            _ => Self::Top,
        }
    }

    pub(crate) fn other(self) -> Self {
        match self {
            Self::Top => Self::Side,
            Self::Side => Self::Top,
        }
    }
}

/// What the Chrome knows about one tab for the strip.
pub(crate) struct TabInfo {
    pub title: String,
}

/// What the user asked the tab strip to do.
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Select(usize),
    Close(usize),
    New,
}

pub(crate) fn bar(
    ui: &mut Ui,
    tabs: &[TabInfo],
    active: usize,
    placement: Placement,
) -> Option<Action> {
    match placement {
        Placement::Top => top(ui, tabs, active),
        Placement::Side => side(ui, tabs, active),
    }
}

/// A row of tabs above the toolbar.
fn top(ui: &mut Ui, tabs: &[TabInfo], active: usize) -> Option<Action> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
        for (index, tab) in tabs.iter().enumerate() {
            let selected = index == active;
            if tab_button(ui, tab, selected, 160.0).clicked() {
                action = Some(Action::Select(index));
            }
            if tabs.len() > 1 && close_button(ui).clicked() {
                action = Some(Action::Close(index));
            }
        }
        if new_button(ui).clicked() {
            action = Some(Action::New);
        }
    });
    action
}

/// A column of tabs beside the page.
fn side(ui: &mut Ui, tabs: &[TabInfo], active: usize) -> Option<Action> {
    let mut action = None;

    if ui
        .add_sized([ui.available_width(), 28.0], new_tab_button())
        .clicked()
    {
        action = Some(Action::New);
    }
    ui.add_space(4.0);

    ScrollArea::vertical()
        .id_salt("side-tabs")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (index, tab) in tabs.iter().enumerate() {
                ui.horizontal(|ui| {
                    let close = tabs.len() > 1;
                    let spacing = ui.spacing().item_spacing.x;
                    let close_width = if close { 24.0 } else { 0.0 };
                    let width = (ui.available_width() - close_width - spacing).max(72.0);
                    if tab_button(ui, tab, index == active, width).clicked() {
                        action = Some(Action::Select(index));
                    }
                    if close && close_button(ui).clicked() {
                        action = Some(Action::Close(index));
                    }
                });
            }
        });

    action
}

fn tab_button(ui: &mut Ui, tab: &TabInfo, selected: bool, width: f32) -> Response {
    ui.add_sized(
        [width, 28.0],
        Button::selectable(selected, tab.title.as_str()).truncate(),
    )
}

fn close_button(ui: &mut Ui) -> Response {
    ui.small_button("×").on_hover_text("Close tab")
}

fn new_button(ui: &mut Ui) -> Response {
    ui.add(
        Button::new("+")
            .frame(false)
            .min_size(egui::vec2(28.0, 28.0)),
    )
    .on_hover_text("New tab")
}

fn new_tab_button() -> Button<'static> {
    Button::new("+ New tab")
}
