/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Build script of the `crow` crate.
//!
//! The engine's former crates are modules of `crow` now, so their build
//! scripts run here. Each module's generated files go to `OUT_DIR/<module>/`,
//! where files with the same name cannot overwrite each other.

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo"));
    copy_script_bindings_output(&out_dir);
}

/// Copies the files that `script_bindings` generates for the modules that
/// `include!` them. This works around a limitation of rust-analyzer:
/// <https://github.com/rust-lang/rust-analyzer/issues/17040>
fn copy_script_bindings_output(out_dir: &Path) {
    let bindings = PathBuf::from(
        env::var_os("DEP_SCRIPT_BINDINGS_CRATE_OUT_DIR")
            .expect("script_bindings sets DEP_SCRIPT_BINDINGS_CRATE_OUT_DIR"),
    );

    let script = out_dir.join("script");
    for file in [
        "InterfaceTypes.rs",
        "DomTypeHolder.rs",
        "InterfaceObjectMap.rs",
        "ConcreteInheritTypes.rs",
        "UnionTypes.rs",
        "InterfaceObjectMapPhf.rs",
        "ContentEventHandlerNames.rs",
    ] {
        copy_generated(&bindings.join(file), &script.join(file), "script");
    }
    copy_generated_dir(
        &bindings.join("ConcreteBindings"),
        &script.join("ConcreteBindings"),
        "script",
    );

    if env::var_os("CARGO_FEATURE_WEBGPU").is_some() {
        let webgpu = out_dir.join("script_webgpu");
        copy_generated_dir(
            &bindings.join("WebGPUConcreteBindings"),
            &webgpu.join("ConcreteBindings"),
            "script_webgpu",
        );
        copy_generated(
            &bindings.join("WebGPUConcreteInheritTypes.rs"),
            &webgpu.join("ConcreteInheritTypes.rs"),
            "script_webgpu",
        );
    }

    let webcrypto = out_dir.join("script_webcrypto");
    copy_generated_dir(
        &bindings.join("WebCryptoConcreteBindings"),
        &webcrypto.join("ConcreteBindings"),
        "script_webcrypto",
    );
    copy_generated(
        &bindings.join("WebCryptoConcreteInheritTypes.rs"),
        &webcrypto.join("ConcreteInheritTypes.rs"),
        "script_webcrypto",
    );
}

fn copy_generated_dir(from: &Path, to: &Path, module: &str) {
    println!("cargo::rerun-if-changed={}", from.display());
    std::fs::create_dir_all(to).expect("create generated directory");
    for entry in std::fs::read_dir(from).expect("read generated directory") {
        let path = entry.expect("read generated directory entry").path();
        if path.is_file() {
            copy_generated(
                &path,
                &to.join(path.file_name().expect("file name")),
                module,
            );
        }
    }
}

/// Copies one generated file into the directory of `module`. The code was
/// generated for a crate of its own, so `crate::` paths gain the module, and
/// `include!`s of `OUT_DIR` files look in the module's directory.
fn copy_generated(from: &Path, to: &Path, module: &str) {
    println!("cargo::rerun-if-changed={}", from.display());
    std::fs::create_dir_all(to.parent().expect("parent directory")).expect("create directory");
    let text =
        std::fs::read_to_string(from).unwrap_or_else(|error| panic!("{}: {error}", from.display()));
    let text = rebase_crate_paths(&text, module).replace(
        "env!(\"OUT_DIR\"), \"/",
        &format!("env!(\"OUT_DIR\"), \"/{module}/"),
    );
    std::fs::write(to, text).unwrap_or_else(|error| panic!("{}: {error}", to.display()));
}

/// Rewrites `crate::` (and `$crate::`) to `crate::<module>::`, leaving
/// identifiers that only end in `crate`, such as `my_crate::`, alone.
fn rebase_crate_paths(text: &str, module: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut rest = text;
    while let Some(index) = rest.find("crate::") {
        let before = rest[..index].chars().next_back();
        out.push_str(&rest[..index + "crate::".len()]);
        if !before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            out.push_str(module);
            out.push_str("::");
        }
        rest = &rest[index + "crate::".len()..];
    }
    out.push_str(rest);
    out
}
