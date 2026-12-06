/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::marker::PhantomData;
use std::ptr;

use crate::background_hang_monitor_api::{HangProfile, HangProfileSymbol};

const MAX_NATIVE_FRAMES: usize = 1024;

pub trait Sampler: Send {
    fn suspend_and_sample_thread(&self) -> Result<NativeStack, ()>;
}

// Implementing this type on `PhantomData` allows avoiding dead code warnings.
pub(crate) type DummySampler = PhantomData<()>;

impl Sampler for DummySampler {
    fn suspend_and_sample_thread(&self) -> Result<NativeStack, ()> {
        Err(())
    }
}

// Where lib.rs uses the DummySampler, nothing fills in or reads a stack. These
// are `allow`, not `expect`: the platforms can't all be checked in one build.
#[cfg_attr(
    any(
        not(feature = "sampler"),
        all(
            target_os = "linux",
            any(
                target_arch = "arm",
                target_arch = "aarch64",
                target_env = "ohos",
                target_env = "musl"
            )
        ),
        all(target_os = "windows", target_arch = "aarch64"),
        target_os = "freebsd"
    ),
    allow(dead_code)
)]
pub struct NativeStack {
    instruction_ptrs: [*mut std::ffi::c_void; MAX_NATIVE_FRAMES],
    stack_ptrs: [*mut std::ffi::c_void; MAX_NATIVE_FRAMES],
    count: usize,
}

impl Default for NativeStack {
    fn default() -> Self {
        NativeStack {
            instruction_ptrs: [ptr::null_mut(); MAX_NATIVE_FRAMES],
            stack_ptrs: [ptr::null_mut(); MAX_NATIVE_FRAMES],
            count: 0,
        }
    }
}

impl NativeStack {
    // The Windows sampler fills in the stack itself.
    #[cfg_attr(
        any(
            not(feature = "sampler"),
            target_os = "windows",
            all(
                target_os = "linux",
                any(
                    target_arch = "arm",
                    target_arch = "aarch64",
                    target_env = "ohos",
                    target_env = "musl"
                )
            ),
            target_os = "freebsd"
        ),
        allow(dead_code)
    )]
    pub fn process_register(
        &mut self,
        instruction_ptr: *mut std::ffi::c_void,
        stack_ptr: *mut std::ffi::c_void,
    ) -> Result<(), ()> {
        if self.count >= MAX_NATIVE_FRAMES {
            return Err(());
        }
        self.instruction_ptrs[self.count] = instruction_ptr;
        self.stack_ptrs[self.count] = stack_ptr;
        self.count += 1;
        Ok(())
    }

    pub fn to_hangprofile(&self) -> HangProfile {
        let mut profile = HangProfile {
            backtrace: Vec::new(),
        };
        for ip in self.instruction_ptrs.iter().rev() {
            if ip.is_null() {
                continue;
            }
            backtrace::resolve(*ip, |symbol| {
                let name = symbol
                    .name()
                    .map(|n| String::from_utf8_lossy(n.as_bytes()).to_string());
                // demangle if possible -
                // the `rustc_demangle` crate transparently supports both
                // "legacy" (C++ style) and "v0" mangling formats.
                #[cfg(feature = "sampler")]
                let name = name.map(|n| rustc_demangle::demangle(&n).to_string());

                let filename = symbol.filename().map(|n| n.to_string_lossy().to_string());
                let lineno = symbol.lineno();
                profile.backtrace.push(HangProfileSymbol {
                    name,
                    filename,
                    lineno,
                });
            });
        }
        profile
    }
}
