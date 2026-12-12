/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Benchmarks for loading documents: the time from asking the WebView to
//! navigate until the document and its subresources have loaded. This covers
//! the navigation through the constellation, HTML parsing, the DOM, style and
//! the first layout.
//!
//! The pages are `data:` URLs, whose origins are opaque, so the engine cannot
//! reuse a script thread for them: every load starts a new script thread with
//! its own JavaScript runtime, as a cross-site navigation does. For small pages
//! that dominates the time. The previous page's script thread shuts down in the
//! background, and its teardown can overlap the next measured load.

mod common;

use std::time::{Duration, Instant};

use criterion::{BenchmarkId, Criterion, Throughput};
use satellite::WebViewBuilder;
use url::Url;

use crate::common::{BenchHarness, dom_page, html_url, table_page, text_page};

fn bench_documents(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("page_load");

    let blank = Url::parse("about:blank").expect("about:blank is a valid URL");
    group.bench_function("about_blank", |b| {
        harness.iter_settled(b, || harness.load(blank.clone()))
    });

    for count in [100, 1_000, 5_000] {
        let url = html_url(&dom_page(count));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::new("dom_elements", count), &url, |b, url| {
            harness.iter_settled(b, || harness.load(url.clone()))
        });
    }

    for count in [10, 100, 1_000] {
        let url = html_url(&text_page(count));
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::new("paragraphs", count), &url, |b, url| {
            harness.iter_settled(b, || harness.load(url.clone()))
        });
    }

    for rows in [50, 500] {
        let url = html_url(&table_page(rows));
        group.throughput(Throughput::Elements(rows as u64));
        group.bench_with_input(BenchmarkId::new("table_rows", rows), &url, |b, url| {
            harness.iter_settled(b, || harness.load(url.clone()))
        });
    }

    group.finish();
}

fn bench_webview_lifecycle(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("webview");

    // Creating a WebView starts a new browsing context. Dropping it only asks
    // the engine to tear the context down, so the drop happens outside the
    // measured time. The teardown itself runs in the background and can
    // overlap the next measured creation.
    group.bench_function("create_and_load_blank", |b| {
        b.iter_custom(|iterations| {
            let mut total = Duration::ZERO;
            for _ in 0..iterations {
                let start = Instant::now();
                let webview = WebViewBuilder::new(harness.servo(), harness.rendering_context())
                    .url(Url::parse("about:blank").expect("about:blank is a valid URL"))
                    .build();
                harness.spin_until("a new WebView to load", || {
                    matches!(
                        webview.load_status(),
                        satellite::LoadStatus::Complete | satellite::LoadStatus::Stopped
                    )
                });
                total += start.elapsed();
                drop(webview);
                harness.settle();
            }
            total
        })
    });

    group.finish();
}

fn main() {
    let harness = BenchHarness::new();
    let mut criterion = common::criterion();
    bench_documents(&mut criterion, &harness);
    bench_webview_lifecycle(&mut criterion, &harness);
    criterion.final_summary();
}
