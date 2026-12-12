/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Build script of the `satellite` crate.
//!
//! The engine's former crates are modules of `satellite` now, so their build
//! scripts run here. Each module's generated files go to `OUT_DIR/<module>/`,
//! where files with the same name cannot overwrite each other.

use std::env;
use std::path::{Path, PathBuf};

#[path = "../allocator/build.rs"]
mod allocator_build;
#[path = "../devtools/build.rs"]
mod devtools_build;
#[path = "../shared/embedder/build.rs"]
mod embedder_traits_build;
#[path = "../media/backends/ohos/build.rs"]
mod media_ohos_build;
#[path = "../script_bindings/build.rs"]
mod script_bindings_build;

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"),
    );

    // The generator's own output, before it is split between the modules.
    let bindings = out_dir.join("webidl_codegen");
    script_bindings_build::generate(&manifest_dir.join("../script_bindings"), &bindings);
    copy_script_bindings_module(&bindings, &out_dir.join("script_bindings"));
    copy_script_bindings_output(&bindings, &out_dir);

    media_ohos_build::emit_sdk_api_cfgs();
    embedder_traits_build::emit_profile_cfgs(&out_dir);
    allocator_build::emit_jemalloc_cfg();

    if env::var_os("CARGO_FEATURE_DEVTOOLS").is_some() {
        devtools_build::write_build_id(&out_dir.join("devtools"));
    }
}

/// Copies the generated code that the `script_bindings` module `include!`s.
fn copy_script_bindings_module(bindings: &Path, to: &Path) {
    for file in [
        "Globals.rs",
        "InheritTypes.rs",
        "PrototypeList.rs",
        "DomTypes.rs",
        "GenericUnionTypes.rs",
        "RegisterBindings.rs",
    ] {
        copy_generated(&bindings.join(file), &to.join(file), "script_bindings");
    }
    copy_generated_dir(
        &bindings.join("Bindings"),
        &to.join("Bindings"),
        "script_bindings",
    );
}

/// Copies the files that `script_bindings` generates for the modules that
/// `include!` them. This works around a limitation of rust-analyzer:
/// <https://github.com/rust-lang/rust-analyzer/issues/17040>
fn copy_script_bindings_output(bindings: &Path, out_dir: &Path) {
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

/// Crates that are now modules of satellite, as the bindings generator names them,
/// and the module each became.
const MERGED_CRATE_PATHS: &[(&str, &str)] = &[
    ("malloc_size_of::", "malloc_size_of::"),
    ("servo_url::", "url::"),
];

/// Copies one generated file into the directory of `module`. The code was
/// generated for a crate of its own, so `crate::` paths gain the module, and
/// `include!`s of `OUT_DIR` files look in the module's directory.
///
/// The sources are this script's own output, so they are not
/// `rerun-if-changed` paths: that would rerun the script on every build.
fn copy_generated(from: &Path, to: &Path, module: &str) {
    std::fs::create_dir_all(to.parent().expect("parent directory")).expect("create directory");
    let text =
        std::fs::read_to_string(from).unwrap_or_else(|error| panic!("{}: {error}", from.display()));
    let text = rebase_crate_paths(&text, module);
    let text = prefix_paths(&text, "script_bindings::", "crate::").replace(
        "env!(\"OUT_DIR\"), \"/",
        &format!("env!(\"OUT_DIR\"), \"/{module}/"),
    );
    let text = MERGED_CRATE_PATHS.iter().fold(text, |text, (old, new)| {
        prefix_paths(&text, old, "crate::")
            .replace(&format!("crate::{old}"), &format!("crate::{new}"))
    });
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

/// Puts `prefix` before each path that starts with `path`, unless the path is
/// already qualified (`x::path`) or only ends in it (`my_path`).
fn prefix_paths(text: &str, path: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut rest = text;
    while let Some(index) = rest.find(path) {
        let before = rest[..index].chars().next_back();
        out.push_str(&rest[..index]);
        if !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':') {
            out.push_str(prefix);
        }
        out.push_str(path);
        rest = &rest[index + path.len()..];
    }
    out.push_str(rest);
    out
}
