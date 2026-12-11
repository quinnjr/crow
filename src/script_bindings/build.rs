/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use std::{env, fmt};

use phf_shared::{self, FmtConst};
use serde_json::{self, Value};

/// Runs the WebIDL bindings generator in `source_dir` (this directory), writing
/// the generated code to `out_dir`.
pub(crate) fn generate(source_dir: &Path, out_dir: &Path) {
    let start = Instant::now();

    let style_out_dir = PathBuf::from(env::var_os("DEP_SERVO_STYLE_CRATE_OUT_DIR").unwrap());
    let css_properties_json = style_out_dir.join("css-properties.json");

    for path in [
        "webidls",
        "codegen",
        "third_party/WebIDL/parser/WebIDL.py",
        "third_party/ply",
    ] {
        println!(
            "cargo::rerun-if-changed={}",
            source_dir.join(path).display()
        );
    }
    println!("cargo::rerun-if-changed={}", css_properties_json.display());
    println!("cargo::rerun-if-env-changed=PYTHON3");

    std::fs::create_dir_all(out_dir).unwrap();
    let status = find_python()
        .current_dir(source_dir)
        .arg("codegen/run.py")
        .arg(&css_properties_json)
        .arg(out_dir)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .status()
        .unwrap();
    if !status.success() {
        std::process::exit(1)
    }

    println!("Binding generation completed in {:?}", start.elapsed());

    let json = out_dir.join("InterfaceObjectMapData.json");
    let json: Value = serde_json::from_reader(File::open(json).unwrap()).unwrap();
    let mut map = phf_codegen::Map::new();
    for (key, value) in json.as_object().unwrap() {
        let parts = value.as_array().unwrap();
        map.entry(
            Bytes(key),
            format!(
                "Interface {{ define: {}, enabled: {} }}",
                parts[0].as_str().unwrap(),
                parts[1].as_str().unwrap()
            ),
        );
    }
    let phf = out_dir.join("InterfaceObjectMapPhf.rs");
    let mut phf = File::create(phf).unwrap();
    writeln!(
        &mut phf,
        "pub(crate) static MAP: phf::Map<&'static [u8], Interface> = {};",
        map.build(),
    )
    .unwrap();
}

#[derive(Eq, Hash, PartialEq)]
struct Bytes<'a>(&'a str);

impl FmtConst for Bytes<'_> {
    fn fmt_const(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "b\"{}\"", self.0)
    }
}

impl phf_shared::PhfHash for Bytes<'_> {
    fn phf_hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
        self.0.as_bytes().phf_hash(hasher)
    }
}

/// Tests whether a python command runs and is new enough for the bindings generator, which needs
/// Python 3.10 or newer. Returns Ok(()) if so, Err with a message if not.
fn try_python_command(program: &str) -> Result<(), String> {
    let output = Command::new(program)
        .args([
            "-c",
            "import sys; print(sys.version.split()[0]); sys.exit(sys.version_info < (3, 10))",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| format!("`{program}` failed to run (is it installed?)"))?;
    if output.status.success() {
        return Ok(());
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.code() == Some(1) && !version.is_empty() {
        return Err(format!(
            "`{program}` is Python {version}, but the build needs Python 3.10 or newer"
        ));
    }
    Err(format!(
        "`{program}` failed with {}",
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// Finds a suitable python.
///
/// The `PYTHON3` environment variable names the interpreter to use, as it does for Stylo's build
/// script. Without it we try `python3` and `python` in that order.
fn find_python() -> Command {
    if let Some(python) = env::var("PYTHON3").ok().filter(|python| !python.is_empty()) {
        if let Err(error) = try_python_command(&python) {
            panic!("The python that the PYTHON3 environment variable names does not work: {error}");
        }
        return Command::new(python);
    }

    let python3_result = try_python_command("python3");
    if python3_result.is_ok() {
        return Command::new("python3");
    }

    let python_result = try_python_command("python");
    if python_result.is_ok() {
        return Command::new("python");
    }

    println!("cargo:warning={}", python3_result.unwrap_err());
    println!("cargo:warning={}", python_result.unwrap_err());

    panic!(
        "No suitable python found! Tried: `python3`, `python`. \
        Install Python 3.10 or newer, or set PYTHON3."
    );
}
