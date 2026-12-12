/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The build script writes each former crate's generated files into its own
//! directory of `OUT_DIR`, so files with the same name cannot overwrite each other.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn generated(module: &str, file: &str) -> String {
    let path = Path::new(env!("OUT_DIR")).join(module).join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Runs `check` on the path and text of each of `files`, and returns the sum of its
/// results. There are tens of megabytes of generated code, and searching them without
/// optimizations is slow, so this uses every core.
fn check_files(files: &[PathBuf], check: impl Fn(&Path, &str) -> usize + Sync) -> usize {
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get());
    let next_file = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut sum = 0;
                    while let Some(path) = files.get(next_file.fetch_add(1, Ordering::Relaxed)) {
                        let text = std::fs::read_to_string(path).expect("read");
                        sum += check(path, &text);
                    }
                    sum
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a check failed"))
            .sum()
    })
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
    let out_dir = Path::new(env!("OUT_DIR"));
    let mut paths = 0;
    for module in copied_modules() {
        let files = files_in(&out_dir.join(module).join("ConcreteBindings"));
        paths += check_files(&files, |path, text| {
            // Every path to the module is `crate::`-qualified.
            text.match_indices("script_bindings::")
                .inspect(|(index, _)| {
                    assert!(
                        text[..*index].ends_with("crate::"),
                        "{} at byte {index}",
                        path.display()
                    );
                })
                .count()
        });
    }
    assert!(paths > 0, "no copy names script_bindings");
}

/// The modules whose generated files are copies made for them.
fn copied_modules() -> Vec<&'static str> {
    let mut modules = vec!["script", "script_webcrypto"];
    if cfg!(feature = "webgpu") {
        modules.push("script_webgpu");
    }
    modules
}

fn files_in(directory: &Path) -> Vec<PathBuf> {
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
        includes += check_files(&files_in(&out_dir.join(module)), |path, text| {
            let start = "env!(\"OUT_DIR\"), \"/";
            text.match_indices(start)
                .inspect(|(index, _)| {
                    let rest = &text[index + start.len()..];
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
                })
                .count()
        });
    }
    assert!(includes > 0, "no copy includes an OUT_DIR file");
}
