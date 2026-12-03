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
