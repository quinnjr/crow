/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Benchmarks for running JavaScript through `WebView::evaluate_javascript`.
//!
//! Every measurement includes the round trip from the embedder to the script
//! thread and back. The `round_trip` benchmark measures that cost alone, so it
//! can be subtracted from the others.

mod common;

use criterion::{BenchmarkId, Criterion, Throughput};

use crate::common::{BenchHarness, dom_page};

fn bench_engine(c: &mut Criterion, harness: &BenchHarness) {
    harness.load_html("<!DOCTYPE html><body></body>");
    let mut group = c.benchmark_group("javascript");

    group.bench_function("round_trip", |b| b.iter(|| harness.evaluate("undefined")));

    group.bench_function("arithmetic_loop_1m", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { let sum = 0; \
                  for (let i = 0; i < 1000000; i++) { sum = (sum + i * 3) % 1000003; } \
                  return sum; })()",
            )
        })
    });

    group.bench_function("recursive_fib_25", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const fib = n => n < 2 ? n : fib(n - 1) + fib(n - 2); \
                  return fib(25); })()",
            )
        })
    });

    group.bench_function("object_allocation_100k", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const objects = []; \
                  for (let i = 0; i < 100000; i++) { objects.push({ index: i, name: 'n' + i }); } \
                  return objects.length; })()",
            )
        })
    });

    group.bench_function("json_round_trip", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const data = []; \
                  for (let i = 0; i < 10000; i++) { data.push({ id: i, tags: ['a', 'b'], ok: true }); } \
                  return JSON.parse(JSON.stringify(data)).length; })()",
            )
        })
    });

    group.bench_function("string_building", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const parts = []; \
                  for (let i = 0; i < 100000; i++) { parts.push(i.toString(36)); } \
                  return parts.join(',').length; })()",
            )
        })
    });

    group.bench_function("regexp", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const text = 'user@example.com, other@example.org; '.repeat(2000); \
                  return text.match(/[a-z]+@[a-z]+\\.[a-z]+/g).length; })()",
            )
        })
    });

    group.finish();
}

fn bench_dom(c: &mut Criterion, harness: &BenchHarness) {
    let mut group = c.benchmark_group("dom");

    harness.load_html("<!DOCTYPE html><body><div id=container></div></body>");
    for count in [100, 1_000, 10_000] {
        group.throughput(Throughput::Elements(count));
        group.bench_with_input(
            BenchmarkId::new("create_and_append", count),
            &count,
            |b, count| {
                let script = format!(
                    "(() => {{ const container = document.getElementById('container'); \
                      container.textContent = ''; \
                      for (let i = 0; i < {count}; i++) {{ \
                        const div = document.createElement('div'); \
                        div.className = 'item'; div.textContent = 'Item ' + i; \
                        container.appendChild(div); \
                      }} \
                      return container.childElementCount; }})()"
                );
                harness.iter_settled(b, || harness.evaluate(&script))
            },
        );
    }

    for count in [100, 1_000] {
        group.throughput(Throughput::Elements(count));
        group.bench_with_input(
            BenchmarkId::new("set_inner_html", count),
            &count,
            |b, count| {
                let script = format!(
                    "(() => {{ const container = document.getElementById('container'); \
                  container.innerHTML = '<p class=row><b>bold</b> text</p>'.repeat({count}); \
                  return container.childElementCount; }})()"
                );
                harness.iter_settled(b, || harness.evaluate(&script))
            },
        );
    }

    // These only read the document, so they schedule no rendering and need
    // no settling between iterations.
    harness.load_html(&dom_page(1_000));
    group.throughput(Throughput::Elements(1_000));
    group.bench_function("query_selector_all_1000", |b| {
        b.iter(|| {
            harness
                .evaluate("document.querySelectorAll('#root > .item:nth-child(2n) > span').length")
        })
    });
    group.bench_function("get_element_by_id_1000", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { let found = 0; \
                  for (let i = 0; i < 1000; i++) { if (document.getElementById('item' + i)) found++; } \
                  return found; })()",
            )
        })
    });
    group.bench_function("tree_walk_1000", |b| {
        b.iter(|| {
            harness.evaluate(
                "(() => { const walker = document.createTreeWalker(document.body); \
                  let nodes = 0; while (walker.nextNode()) nodes++; return nodes; })()",
            )
        })
    });

    group.finish();
}

fn main() {
    let harness = BenchHarness::new();
    let mut criterion = common::criterion();
    bench_engine(&mut criterion, &harness);
    bench_dom(&mut criterion, &harness);
    criterion.final_summary();
}
