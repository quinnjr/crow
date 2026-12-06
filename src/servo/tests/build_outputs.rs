/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The build script writes each former crate's generated files into its own
//! directory of `OUT_DIR`, so files with the same name cannot overwrite each other.

use std::path::Path;

fn generated(module: &str, file: &str) -> String {
    let path = Path::new(env!("OUT_DIR")).join(module).join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn script_webcrypto_bindings_are_separate_from_script() {
    let script = generated("script", "ConcreteInheritTypes.rs");
    let webcrypto = generated("script_webcrypto", "ConcreteInheritTypes.rs");
    assert_ne!(script, webcrypto);
}

#[cfg(feature = "webgpu")]
#[test]
fn script_webgpu_bindings_are_separate_from_script() {
    let script = generated("script", "ConcreteInheritTypes.rs");
    let webgpu = generated("script_webgpu", "ConcreteInheritTypes.rs");
    assert_ne!(script, webgpu);
    assert_ne!(
        generated("script_webcrypto", "ConcreteInheritTypes.rs"),
        webgpu
    );
}

#[test]
fn script_bindings_code_is_generated_for_its_module() {
    let dom_types = generated("script_bindings", "DomTypes.rs");
    assert!(dom_types.contains("crate::script_bindings::"));
    let binding = generated("script_bindings", "Bindings/NodeBinding.rs");
    assert!(binding.contains("crate::script_bindings::"));
}

#[test]
fn script_copies_name_script_bindings_by_its_module_path() {
    for module in copied_modules() {
        let directory = Path::new(env!("OUT_DIR"))
            .join(module)
            .join("ConcreteBindings");
        for entry in std::fs::read_dir(&directory).expect("read ConcreteBindings") {
            let path = entry.expect("entry").path();
            let text = std::fs::read_to_string(&path).expect("read");
            // Every path to the module is `crate::`-qualified.
            assert_eq!(
                text.matches("script_bindings::").count(),
                text.matches("crate::script_bindings::").count(),
                "{}",
                path.display()
            );
        }
    }
}

/// The modules whose generated files are copies made for them.
fn copied_modules() -> Vec<&'static str> {
    let mut modules = vec!["script", "script_webcrypto"];
    if cfg!(feature = "webgpu") {
        modules.push("script_webgpu");
    }
    modules
}

fn files_in(directory: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).expect("read generated directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            files.extend(files_in(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn copies_include_files_from_their_own_module_directory() {
    let out_dir = Path::new(env!("OUT_DIR"));
    let mut includes = 0;
    for module in copied_modules() {
        for path in files_in(&out_dir.join(module)) {
            let text = std::fs::read_to_string(&path).expect("read");
            for (index, _) in text.match_indices("env!(\"OUT_DIR\"), \"/") {
                let rest = &text[index + "env!(\"OUT_DIR\"), \"/".len()..];
                let included = &rest[..rest.find('"').expect("end of the included path")];
                assert!(
                    included.starts_with(&format!("{module}/")),
                    "{} includes {included}, outside {module}/",
                    path.display()
                );
                assert!(
                    out_dir.join(included).is_file(),
                    "{} includes {included}, which does not exist",
                    path.display()
                );
                includes += 1;
            }
        }
    }
    assert!(includes > 0, "no copy includes an OUT_DIR file");
}
