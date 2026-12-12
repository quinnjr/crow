/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SPIKE: tests for running an LLM in a child process.
//!
//! This binary is its own child: `LlmProcess::spawn` re-runs it with
//! `--llm-process <token>`. Set `SATELLITE_LLM_TEST_MODEL` to a small GGUF model to
//! also run a real generation, and `SATELLITE_LLM_TEST_BACKEND` to require the
//! backend it runs on.

use satellite::{LLM_PROCESS_FLAG, LlmConfig, LlmEvent, LlmLoadError, LlmProcess, run_llm_process};

/// The child starts and talks to the parent, and reports a model that can't
/// be loaded instead of crashing.
fn test_llm_process_reports_missing_model() -> Result<(), String> {
    let mut process = LlmProcess::spawn(LlmConfig::new("/nonexistent/model.gguf"))
        .map_err(|error| error.to_string())?;
    match process.wait_until_ready() {
        Err(LlmLoadError::LoadFailed(_)) => {},
        other => return Err(format!("expected a load failure, got {other:?}")),
    }
    let events = process
        .generate("hello", 4)
        .map_err(|error| error.to_string())?;
    match events.recv() {
        Ok(LlmEvent::Error(_)) => Ok(()),
        other => Err(format!("expected an error event, got {other:?}")),
    }
}

fn test_llm_process_generates() -> Result<(), String> {
    let Ok(model) = std::env::var("SATELLITE_LLM_TEST_MODEL") else {
        println!("SATELLITE_LLM_TEST_MODEL not set; skipping generation");
        return Ok(());
    };
    let mut config = LlmConfig::new(model);
    config.temperature = 0.0;
    config.seed = Some(1);
    let mut process = LlmProcess::spawn(config).map_err(|error| error.to_string())?;
    let backend = process
        .wait_until_ready()
        .map_err(|error| error.to_string())?;
    println!("LLM process running on: {backend}");
    // Set SATELLITE_LLM_TEST_BACKEND (for example to `cuda`) to require a backend.
    if let Ok(expected) = std::env::var("SATELLITE_LLM_TEST_BACKEND") &&
        backend != expected
    {
        return Err(format!("expected the {expected} backend, got {backend}"));
    }
    let events = process
        .generate("What is the capital of France?", 32)
        .map_err(|error| error.to_string())?;
    let mut text = String::new();
    loop {
        match events.recv().map_err(|error| format!("{error:?}"))? {
            LlmEvent::Token(token) => text.push_str(&token),
            LlmEvent::Done => break,
            LlmEvent::Error(error) => return Err(error),
        }
    }
    println!("LLM process (pid {}) said: {text}", process.pid());
    if text.is_empty() {
        return Err("no text generated".into());
    }
    Ok(())
}

type TestFn = fn() -> Result<(), String>;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|arg| arg == LLM_PROCESS_FLAG) &&
        let Some(token) = args.get(index + 1)
    {
        return run_llm_process(token.clone());
    }

    // See nextest custom test harness requirements:
    // <https://nexte.st/docs/design/custom-test-harnesses/>
    if args.iter().any(|arg| arg == "--ignored") {
        return;
    }
    let tests: [(&str, TestFn); 2] = [
        (
            "test_llm_process_reports_missing_model",
            test_llm_process_reports_missing_model,
        ),
        ("test_llm_process_generates", test_llm_process_generates),
    ];
    if args.iter().any(|arg| arg == "--list") {
        for (name, _) in tests {
            println!("{name}: test");
        }
        return;
    }
    // nextest runs each test on its own as `<binary> <name> --exact`.
    // `cargo test` passes substring filters, and options that take a value.
    let exact = args.iter().any(|arg| arg == "--exact");
    let mut filters = Vec::new();
    let mut skips = Vec::new();
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--skip" => skips.extend(rest.next().map(String::as_str)),
            "--test-threads" | "--format" | "--color" | "--logfile" | "--shuffle-seed" | "-Z" => {
                rest.next();
            },
            _ if arg.starts_with("--skip=") => skips.push(&arg["--skip=".len()..]),
            _ if arg.starts_with('-') => {},
            _ => filters.push(arg.as_str()),
        }
    }
    let matches = |name: &str, pattern: &str| {
        if exact {
            name == pattern
        } else {
            name.contains(pattern)
        }
    };
    let (mut passed, mut failed) = (0, 0);
    for (name, test) in tests {
        let selected = filters.is_empty() || filters.iter().any(|pattern| matches(name, pattern));
        if !selected || skips.iter().any(|pattern| matches(name, pattern)) {
            continue;
        }
        match test() {
            Ok(()) => {
                println!("{name} ... ok");
                passed += 1;
            },
            Err(error) => {
                println!("{name} ... FAILED: {error}");
                failed += 1;
            },
        }
    }
    println!("test result: {passed} passed; {failed} failed");
    if failed > 0 {
        std::process::exit(1);
    }
}
