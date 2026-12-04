/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! SPIKE: tests for running an LLM in a child process.
//!
//! This binary is its own child: `LlmProcess::spawn` re-runs it with
//! `--llm-process <token>`. Set `CROW_LLM_TEST_MODEL` to a small GGUF model to
//! also run a real generation.

use crow::{LLM_PROCESS_FLAG, LlmConfig, LlmEvent, LlmProcess, run_llm_process};

/// The child starts and talks to the parent, and reports a model that can't
/// be loaded instead of crashing.
fn test_llm_process_reports_missing_model() -> Result<(), String> {
    let mut process = LlmProcess::spawn(LlmConfig::new("/nonexistent/model.gguf"))
        .map_err(|error| error.to_string())?;
    if process.wait_until_ready().is_ok() {
        return Err("loading a missing model should fail".into());
    }
    let events = process
        .generate("hello", 4, false)
        .map_err(|error| error.to_string())?;
    match events.recv() {
        Ok(LlmEvent::Error(_)) => Ok(()),
        other => Err(format!("expected an error event, got {other:?}")),
    }
}

fn test_llm_process_generates() -> Result<(), String> {
    let Ok(model) = std::env::var("CROW_LLM_TEST_MODEL") else {
        println!("CROW_LLM_TEST_MODEL not set; skipping generation");
        return Ok(());
    };
    let mut config = LlmConfig::new(model);
    config.temperature = 0.0;
    config.seed = Some(1);
    let mut process = LlmProcess::spawn(config).map_err(|error| error.to_string())?;
    let backend = process.wait_until_ready()?;
    println!("LLM process running on backend: {backend}");
    let events = process
        .generate("What is the capital of France?", 32, true)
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|arg| arg == LLM_PROCESS_FLAG) {
        if let Some(token) = args.get(index + 1) {
            return run_llm_process(token.clone());
        }
    }

    // See nextest custom test harness requirements:
    // <https://nexte.st/docs/design/custom-test-harnesses/>
    if args.iter().any(|arg| arg == "--ignored") {
        return;
    }
    let tests: [(&str, fn() -> Result<(), String>); 2] = [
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
    let filter: Vec<&String> = args
        .iter()
        .skip(1)
        .filter(|arg| !arg.starts_with("--"))
        .collect();
    let mut failed = false;
    for (name, test) in tests {
        if !filter.is_empty() && !filter.iter().any(|arg| *arg == name) {
            continue;
        }
        match test() {
            Ok(()) => println!("{name} ... ok"),
            Err(error) => {
                println!("{name} ... FAILED: {error}");
                failed = true;
            },
        }
    }
    if failed {
        std::process::exit(1);
    }
}
