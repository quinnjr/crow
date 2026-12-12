/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Times building and querying a ruleset the size of a content blocker's.
//! Run with `scripts/test-unit.sh --bench -p satellite-extensions`.

use std::hint::black_box;
use std::time::Instant;

use extensions::dnr::{PreparedRequest, Ruleset};
use extensions::{RequestDetails, ResourceType};
use url::Url;

const DOMAIN_RULES: usize = 300_000;
const PATH_RULES: usize = 20_000;
const REQUESTS: usize = 200_000;

fn main() {
    let mut json = String::from("[");
    for i in 0..DOMAIN_RULES {
        json.push_str(&format!(
            r#"{{"id":{},"action":{{"type":"block"}},"condition":{{"urlFilter":"||tracker{i}.example^"}}}},"#,
            i + 1
        ));
    }
    for i in 0..PATH_RULES {
        json.push_str(&format!(
            r#"{{"id":{},"action":{{"type":"block"}},"condition":{{"urlFilter":"/banner{i}/*.gif","resourceTypes":["image"]}}}},"#,
            DOMAIN_RULES + i + 1
        ));
    }
    json.push_str(r#"{"id":999999999,"priority":2,"action":{"type":"allow"},"condition":{"urlFilter":"||tracker7.example/ok^"}}]"#);

    let start = Instant::now();
    let ruleset = Ruleset::parse(&json).unwrap();
    println!(
        "built {} rules in {:?} ({} unindexed)",
        ruleset.rules.len(),
        start.elapsed(),
        ruleset.unindexed_rule_count()
    );

    let requests: Vec<RequestDetails> = (0..REQUESTS)
        .map(|i| {
            let url = match i % 4 {
                0 => format!(
                    "https://tracker{}.example/t.js?id={i}",
                    i * 7 % DOMAIN_RULES
                ),
                1 => format!("https://news.example/banner{}/a.gif", i % PATH_RULES),
                2 => format!("https://news.example/article/{i}/index.html?ref=home"),
                _ => format!("https://cdn.example/assets/app.{i}.js"),
            };
            RequestDetails {
                url: Url::parse(&url).unwrap(),
                method: "GET".into(),
                resource_type: ResourceType::Image,
                initiator: Some(Url::parse("https://news.example/").unwrap()),
                is_third_party: Some(i % 2 == 0),
            }
        })
        .collect();

    let start = Instant::now();
    let mut blocked = 0;
    for request in &requests {
        if black_box(ruleset.evaluate_prepared(&PreparedRequest::new(request))).is_some() {
            blocked += 1;
        }
    }
    let elapsed = start.elapsed();
    println!(
        "{REQUESTS} requests in {elapsed:?}: {:.0} ns per request, {blocked} matched",
        elapsed.as_nanos() as f64 / REQUESTS as f64
    );
}
