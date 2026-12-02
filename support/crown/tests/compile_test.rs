/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::env;
use std::path::PathBuf;
use std::sync::LazyLock;

use compiletest_rs as compiletest;

/// The path of the `crown` binary that Cargo built for this test run.
const CROWN_PATH: &str = env!("CARGO_BIN_EXE_crown");

/// The directory that contains the `crown` binary. This is derived from the binary and
/// not from the path of the test executable, because where Cargo places test executables
/// relative to the profile directory differs between Cargo versions.
static PROFILE_PATH: LazyLock<PathBuf> = LazyLock::new(|| {
    PathBuf::from(CROWN_PATH)
        .parent()
        .expect("crown binary should be in a directory")
        .into()
});

fn run_mode(mode: &'static str, bless: bool) {
    let mut config = compiletest::Config {
        bless,
        edition: Some("2021".into()),
        ..Default::default()
    }
    .tempdir();

    let cfg_mode = mode.parse().expect("Invalid mode");
    config.mode = cfg_mode;
    config.src_base = PathBuf::from("tests").join(mode);
    config.rustc_path = PathBuf::from(CROWN_PATH);
    config.target_rustcflags = Some(format!(
        "-L {} -L {} -Zcrate-attr=feature(register_tool) -Zcrate-attr=register_tool(crown)",
        PROFILE_PATH.display(),
        PROFILE_PATH.join("deps").display()
    ));
    // Does not work reliably: https://github.com/servo/servo/pull/30508#issuecomment-1834542203
    // config.link_deps();
    config.strict_headers = true;
    // See https://github.com/Manishearth/compiletest-rs/issues/295
    config.compile_test_exit_code = Some(101);

    compiletest::run_tests(&config);
}

#[test]
fn compile_test() {
    let bless = env::var("BLESS").is_ok_and(|x| !x.trim().is_empty());
    run_mode("compile-fail", bless);
    run_mode("run-pass", bless);
    // UI test fails on windows
    if !cfg!(windows) {
        run_mode("ui", bless);
    }
}
