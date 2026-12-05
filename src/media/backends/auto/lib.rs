/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(all(
    feature = "media-gstreamer",
    not(any(target_os = "android", target_env = "ohos")),
    any(
        all(
            target_os = "android",
            any(target_arch = "arm", target_arch = "aarch64")
        ),
        target_arch = "x86_64",
        target_arch = "aarch64",
    ),
))]
mod platform {
    pub use crate::media_gstreamer::GStreamerBackend as Backend;
}

#[cfg(not(all(
    feature = "media-gstreamer",
    not(any(target_os = "android", target_env = "ohos")),
    any(
        all(
            target_os = "android",
            any(target_arch = "arm", target_arch = "aarch64")
        ),
        target_arch = "x86_64",
        target_arch = "aarch64",
    ),
)))]
mod platform {
    pub use crate::media_dummy::DummyBackend as Backend;
}

pub type Backend = platform::Backend;
