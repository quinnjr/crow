/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Benchmarks for rendering: building the display list, rendering it with
//! WebRender into the software rendering context, and reading the pixels back.
//!
//! A screenshot waits until the rendering is up to date, so the time from a
//! change to a finished screenshot is the time to get that change on screen.

mod common;

use criterion::{BenchmarkId, Criterion};

use crate::common::{BenchHarness, dom_page, table_page, text_page};

/// A page with many layered, transformed and rounded boxes, which are more
/// work for WebRender than plain blocks.
fn effects_page(count: usize) -> String {
    let mut html = String::from(
        "<!DOCTYPE html><html><head><style>\
         body { margin: 0; }\
         .box { position: absolute; width: 60px; height: 60px; border-radius: 12px;\
                opacity: 0.7; box-shadow: 0 4px 8px black;\
                background: linear-gradient(45deg, red, blue); }\
         </style></head><body>",
    );
    for index in 0..count {
        let left = (index * 37) % 740;
        let top = (index * 53) % 540;
        let angle = (index * 7) % 360;
        html.push_str(&format!(
            "<div class=box style='left: {left}px; top: {top}px; transform: rotate({angle}deg)'></div>"
        ));
    }
    html.push_str("</body></html>");
    html
}

fn bench_screenshot(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("paint");

    let pages = [
        ("blank", "<!DOCTYPE html><body></body>".to_owned()),
        ("dom_1000", dom_page(1_000)),
        ("paragraphs_100", text_page(100)),
        ("table_200_rows", table_page(200)),
        ("effects_200", effects_page(200)),
    ];

    for (name, html) in &pages {
        harness.load_html(html);
        // Nothing changes between iterations, so no new display list is built.
        // This measures the screenshot itself: a readiness check through the
        // constellation and the script thread, a full WebRender composite and
        // reading the pixels back.
        group.bench_function(BenchmarkId::new("screenshot_static", name), |b| {
            b.iter(|| harness.screenshot())
        });

        // A change to the background colour needs a new display list and a
        // new frame, but no layout of the boxes.
        // The state lives outside the closure, which Criterion calls again for
        // every sample: see the resize benchmark in layout.rs.
        let mut toggle = false;
        group.bench_function(BenchmarkId::new("repaint_after_change", name), |b| {
            b.iter(|| {
                toggle = !toggle;
                let colour = if toggle { "white" } else { "ivory" };
                harness.evaluate(&format!("document.body.style.background = '{colour}'"));
                harness.screenshot()
            })
        });
    }

    group.finish();
}

fn main() {
    let harness = BenchHarness::new();
    let mut criterion = common::criterion();
    bench_screenshot(&mut criterion, &harness);
    criterion.final_summary();
}
