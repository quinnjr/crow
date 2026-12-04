/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Benchmarks for style and layout on a loaded document.
//!
//! The script-driven benchmarks change the document and then read a layout
//! property such as `offsetHeight`, which makes the engine restyle and lay out
//! the page synchronously, inside the measured script.

mod common;

use criterion::{BenchmarkId, Criterion, Throughput};
use dpi::PhysicalSize;

use crate::common::{BenchHarness, VIEWPORT, dom_page, table_page, text_page};

/// Changes something on the page, then forces a layout `iterations` times.
fn forced_layout_script(change: &str, iterations: usize) -> String {
    format!(
        "(() => {{ let height = 0; \
          for (let i = 0; i < {iterations}; i++) {{ {change}; height += document.body.offsetHeight; }} \
          return height; }})()"
    )
}

fn bench_reflow(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("layout");

    for count in [100, 1_000, 5_000] {
        // Each benchmark leaves the page changed, so each one gets a fresh
        // copy. Otherwise its result would depend on which ran before it.
        let page = dom_page(count);
        group.throughput(Throughput::Elements(count as u64));

        harness.load_html(&page);

        // A change to the root's style invalidates the style of every element.
        let script = forced_layout_script(
            "document.getElementById('root').style.fontSize = (12 + (i % 2)) + 'px'",
            10,
        );
        group.bench_with_input(
            BenchmarkId::new("restyle_all", count),
            &script,
            |b, script| harness.iter_settled(b, || harness.evaluate(script)),
        );

        // A change to one element's box needs only part of the page relaid out.
        harness.load_html(&page);
        let script = forced_layout_script(
            "document.getElementById('item0').style.paddingTop = (i % 2) + 'px'",
            10,
        );
        group.bench_with_input(
            BenchmarkId::new("relayout_one", count),
            &script,
            |b, script| harness.iter_settled(b, || harness.evaluate(script)),
        );

        // Toggling a class goes through selector matching.
        harness.load_html(&page);
        let script = forced_layout_script(
            "document.getElementById('root').classList.toggle('alternate')",
            10,
        );
        group.bench_with_input(
            BenchmarkId::new("class_toggle", count),
            &script,
            |b, script| harness.iter_settled(b, || harness.evaluate(script)),
        );
    }

    for count in [100, 1_000] {
        harness.load_html(&text_page(count));
        group.throughput(Throughput::Elements(count as u64));
        let script = forced_layout_script(
            "document.body.style.width = (400 + (i % 2) * 37) + 'px'",
            10,
        );
        group.bench_with_input(
            BenchmarkId::new("text_rewrap", count),
            &script,
            |b, script| harness.iter_settled(b, || harness.evaluate(script)),
        );
    }

    harness.load_html(&table_page(500));
    group.throughput(Throughput::Elements(500));
    let script = forced_layout_script(
        "document.querySelector('td').textContent = i % 2 ? 'short' : 'a much longer cell'",
        10,
    );
    group.bench_function("table_relayout_500_rows", |b| {
        harness.iter_settled(b, || harness.evaluate(&script))
    });

    group.finish();
}

fn bench_resize(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("resize");
    harness.load_html(&dom_page(1_000));

    // Alternate between two sizes, and wait for each to be rendered, so every
    // iteration lays out and paints the page at a new size.
    let sizes = [
        VIEWPORT,
        PhysicalSize {
            width: VIEWPORT.width / 2,
            height: VIEWPORT.height,
        },
    ];
    // Criterion calls the closure again for every sample, so the state lives
    // outside it. Otherwise a sample with an odd number of iterations would
    // leave the size that the next sample's first iteration then sets again,
    // and that iteration would do nothing.
    let mut next = 0;
    group.bench_function("dom_1000", |b| {
        b.iter(|| {
            next = 1 - next;
            harness.resize(sizes[next]);
            harness.screenshot()
        })
    });
    harness.resize(VIEWPORT);
    harness.screenshot();

    group.finish();
}

fn main() {
    let harness = BenchHarness::new();
    let mut criterion = common::criterion();
    bench_reflow(&mut criterion, &harness);
    bench_resize(&mut criterion, &harness);
    criterion.final_summary();
}
