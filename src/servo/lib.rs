/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Satellite, a web browser engine forked from [Servo](https://servo.org).
//!
//! This crate wires all of the engine's components together as type [`Servo`], along with
//! a Webview implementation, [`WebView`], to create a working web engine.
//!
//! To embed Servo in your application, you need to:
//! 1) Create an instance of a type that implements the [`EventLoopWaker`] trait.
//!    This trait allows Servo to integrate with your application's event loop. Your
//!    [`EventLoopWaker::wake`] implementation needs to ensure that
//!    [`Servo::spin_event_loop`] is eventually called to let Servo process user input,
//!    network events etc.
//! 2) Create a [`Servo`] instance using the [`ServoBuilder`] type. You can optionally
//!    register a [`ServoDelegate`] implementation to subscribe to notifications about
//!    events and customize certain behaviours.
//! 3) Create an instance of a type that implements the [`RenderingContext`] trait.
//!    Note: You can either use one of the existing types in this crate (such as
//!    [`WindowRenderingContext`], [`OffscreenRenderingContext`] or [`SoftwareRenderingContext`])
//!    or provide a custom implementation.
//! 4) For each [`WebView`] in your application, create a [`WebViewBuilder`] by passing
//!    it the [`RenderingContext`] and [`Servo`] instance, and then configure the
//!    builder and use it to create a [`WebView`] instance. The builder must be provided
//!    with a [`WebViewDelegate`] implementation which, at a minimum, should handle
//!    [`WebViewDelegate::notify_new_frame_ready`] by calling [`WebView::paint`]
//!    and presenting the rendered page using [`RenderingContext::present`]. Refer to the
//!    documentation of the [`WebView`] type to learn more about the relation
//!    between a [`WebView`] and its [`RenderingContext`].
//! 5) Run the application's event loop. Your application's event handlers need to
//!    forward input events for a particular [`WebView`] using one of the `notify_*` methods
//!    on that [`WebView`] instance. For example, to forward a mouse event to a [`WebView`],
//!    call the [`WebView::notify_input_event`]. You can also invoke methods on a [`WebView`]
//!    to request certain actions. For instance, the [`WebView::load`] method requests that
//!    Servo navigate to a new page. In both cases, the calls to the [`WebView`] methods
//!    must be followed by calls to [`Servo::spin_event_loop`] to allow Servo to process
//!    those requests.
//!
//! For a minimal working example, refer to the [`winit_minimal`] code.
//!
//! [`winit_minimal`]: https://github.com/quinnjr/satellite/blob/main/src/servo/examples/winit_minimal.rs

#![cfg_attr(crown, feature(register_tool))]
#![cfg_attr(crown, register_tool(crown))]

extern crate js as mozjs;
#[macro_use]
extern crate js;
#[doc(hidden)]
#[macro_use]
pub extern crate satellite_macros as tracing_macros;
#[macro_use]
extern crate log;
#[macro_use]
extern crate stylo_atoms;

mod clipboard_delegate;
mod extension_manager;
#[cfg(feature = "gamepad")]
mod gamepad_delegate;
#[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
mod geoclue;
mod geolocation_delegate;
#[cfg(all(
    feature = "media-gstreamer",
    not(any(target_os = "android", target_env = "ohos"))
))]
mod gstreamer_plugins;
mod javascript_evaluator;
#[cfg(feature = "llm")]
mod llm_process;
mod network_manager;
mod proxies;
mod responders;
mod servo;
mod servo_delegate;
mod site_data_manager;
mod user_content_manager;
mod webview;
mod webview_delegate;

// These are Servo's public exports. Everything (apart from a couple exceptions below)
// should be exported at the root. See <https://github.com/servo/servo/issues/18475>.
// The DOM proc macros (`#[dom_struct]`, `#[derive(JSTraceable)]`) emit these
// names as `crate::…` paths, so they must resolve at the crate root.
pub(crate) use ::js::gc::Traceable as JSTraceable;
/// Whether this build of the engine contains a server through which another program
/// can inspect or drive pages: the `devtools` or the `webdriver` feature. Embedders
/// that must not ship one can assert on this at compile time.
pub const REMOTE_CONTROL_BUILT_IN: bool = cfg!(any(feature = "devtools", feature = "webdriver"));

pub use accesskit;
pub use extension_manager::{
    CrxError, ExtensionId, ExtensionInstallError, ExtensionManager, ExtensionSummary,
    ManifestError, PackageError, RegistryError, RulesetError, ZipError,
};
pub use image::RgbaImage;
pub use keyboard_types::{Code, Key, KeyState, Location, Modifiers, NamedKey};
// This should be replaced with an API on ServoBuilder.
// See <https://github.com/servo/servo/issues/40950>.
pub use resources;
pub use style::Zero;
pub use style_traits::CSSPixel;
pub use webrender_api::units::{
    DeviceIntPoint, DeviceIntRect, DeviceIntSize, DevicePixel, DevicePoint, DeviceVector2D,
};

pub use crate::base::generic_channel::GenericSender;
pub use crate::base::id::WebViewId;
pub use crate::clipboard_delegate::{ClipboardDelegate, StringRequest};
pub use crate::config::opts::{DiagnosticsLogging, DiagnosticsLoggingOption, Opts, OutputOptions};
pub use crate::config::prefs::{PrefValue, Preferences, UserAgentPlatform};
pub use crate::config::{opts, prefs};
pub use crate::embedder_traits::user_contents::UserScript;
pub use crate::embedder_traits::*;
#[cfg(feature = "gamepad")]
pub use crate::gamepad_delegate::{
    GamepadDelegate, GamepadHapticEffectRequest, GamepadHapticEffectRequestType,
};
pub use crate::geolocation_delegate::{GeolocationDelegate, PositionRequest, PositionWatch};
pub use crate::geometry::{
    DeviceIndependentIntRect, DeviceIndependentPixel, convert_rect_to_css_pixel,
};
#[cfg(feature = "llm")]
pub use crate::llm_process::{
    LLM_PROCESS_FLAG, LlmConfig, LlmEvent, LlmLoadError, LlmProcess, run_llm_process,
};
pub use crate::media_thread::{
    GlApi as MediaGlApi, GlContext as MediaGlContext, NativeDisplay as MediaNativeDisplay,
};
pub use crate::net::image_cache::should_panic_hook_suppress_termination;
pub use crate::net_traits::CookieSource;
// This API should probably not be exposed in this way. Instead there should be a fully
// fleshed out public domains API if we want to expose it.
pub use crate::net_traits::pub_domains::is_reg_domain;
pub use crate::network_manager::{CacheEntry, NetworkManager};
pub use crate::paint::WebRenderDebugOption;
pub use crate::paint_api::rendering_context::{
    OffscreenRenderingContext, RenderingContext, SoftwareRenderingContext, WindowRenderingContext,
};
pub(crate) use crate::script_bindings::inheritance::HasParent;
pub(crate) use crate::script_bindings::reflector::{DomObject, MutDomObject, Reflector};
pub(crate) use crate::script_bindings::trace::CustomTraceable;
#[cfg(feature = "multiprocess")]
pub use crate::servo::run_content_process;
pub use crate::servo::{Servo, ServoBuilder};
pub use crate::servo_delegate::{ServoDelegate, ServoError};
pub use crate::site_data_manager::{SiteData, SiteDataManager, StorageType};
pub use crate::url::ServoUrl;
pub use crate::user_content_manager::UserContentManager;
pub use crate::webview::{WebView, WebViewBuilder};
pub use crate::webview_delegate::{
    AlertDialog, AllowOrDenyRequest, AuthenticationRequest, BluetoothDeviceSelectionRequest,
    ColorPicker, ConfirmDialog, ContextMenu, CreateNewWebViewRequest, EmbedderControl, FilePicker,
    InputMethodControl, NavigationRequest, PermissionRequest, PromptDialog, SelectElement,
    SimpleDialog, TooltipControl, WebResourceLoad, WebViewDelegate,
};

#[cfg(feature = "webxr")]
pub mod webxr {
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub use crate::webxr_backends::glwindow::{
        GlWindow, GlWindowDiscovery, GlWindowMode, GlWindowRenderTarget,
    };
    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    pub use crate::webxr_backends::headless::HeadlessMockDiscovery;
    #[cfg(all(feature = "webxr", target_os = "windows"))]
    pub use crate::webxr_backends::openxr::{AppInfo as OpenXrAppInfo, OpenXrDiscovery};
    pub use crate::webxr_backends::{Discovery, MainThreadRegistry, WebXrRegistry};
}

// TODO: The protocol handler interface needs to be cleaned and simplified.
pub mod protocol_handler {
    pub use crate::net::fetch::methods::{DoneChannel, FetchContext};
    pub use crate::net::filemanager_thread::FILE_CHUNK_SIZE;
    pub use crate::net::protocols::{ProtocolHandler, ProtocolRegistry};
    pub use crate::net_traits::filemanager_thread::RelativePos;
    pub use crate::net_traits::http_status::HttpStatus;
    pub use crate::net_traits::request::Request;
    pub use crate::net_traits::response::{Response, ResponseBody};
    pub use crate::net_traits::{NetworkError, ResourceFetchTiming};
    pub use crate::webview_delegate::ProtocolHandlerRegistration;
}

// Before the other modules: they use its macros by bare name.
#[doc(hidden)]
#[macro_use]
#[path = "../script_bindings/lib.rs"]
pub mod script_bindings;

#[doc(hidden)]
#[path = "../layout/lib.rs"]
pub mod layout;

#[doc(hidden)]
#[path = "../script/lib.rs"]
pub mod script;

#[doc(hidden)]
#[path = "../constellation/lib.rs"]
pub mod constellation;

#[cfg(feature = "webgpu")]
#[doc(hidden)]
#[path = "../script_webgpu/lib.rs"]
pub mod script_webgpu;

#[doc(hidden)]
#[path = "../script_webcrypto/lib.rs"]
pub mod script_webcrypto;

#[doc(hidden)]
#[path = "../metrics/lib.rs"]
pub mod metrics;

#[doc(hidden)]
#[path = "../shared/layout/lib.rs"]
pub mod layout_api;

#[doc(hidden)]
#[path = "../shared/script/lib.rs"]
pub mod script_traits;

#[doc(hidden)]
#[path = "../paint/lib.rs"]
pub mod paint;

#[cfg(feature = "devtools")]
#[doc(hidden)]
#[path = "../devtools/lib.rs"]
pub mod devtools;

#[doc(hidden)]
#[path = "../net/lib.rs"]
pub mod net;

#[doc(hidden)]
#[path = "../shared/constellation/lib.rs"]
pub mod constellation_traits;

#[doc(hidden)]
#[path = "../canvas/lib.rs"]
pub mod canvas;

#[cfg(feature = "webgl")]
#[doc(hidden)]
#[path = "../webgl/lib.rs"]
pub mod webgl;

#[doc(hidden)]
#[path = "../storage/lib.rs"]
pub mod storage;

#[doc(hidden)]
#[path = "../media/backends/auto/lib.rs"]
pub mod media_auto;

#[doc(hidden)]
#[path = "../fonts/lib.rs"]
pub mod fonts;

#[cfg(feature = "devtools")]
#[doc(hidden)]
#[path = "../shared/devtools/lib.rs"]
pub mod devtools_traits;

#[cfg(feature = "webxr")]
#[doc(hidden)]
#[path = "../webxr/lib.rs"]
pub mod webxr_backends;

#[cfg(feature = "webgpu")]
#[doc(hidden)]
#[path = "../webgpu/lib.rs"]
pub mod webgpu;

#[doc(hidden)]
#[path = "../shared/net/lib.rs"]
pub mod net_traits;

#[doc(hidden)]
#[path = "../media/media-thread/lib.rs"]
pub mod media_thread;

#[cfg(target_env = "ohos")]
#[doc(hidden)]
#[path = "../media/backends/ohos/lib.rs"]
pub mod media_ohos;

#[cfg(all(
    not(any(target_os = "android", target_env = "ohos")),
    feature = "media-gstreamer"
))]
#[doc(hidden)]
#[path = "../media/backends/gstreamer/lib.rs"]
pub mod media_gstreamer;

#[doc(hidden)]
#[path = "../media/backends/dummy/lib.rs"]
pub mod media_dummy;

#[doc(hidden)]
#[path = "../shared/canvas/lib.rs"]
pub mod canvas_traits;

#[cfg(feature = "bluetooth")]
#[doc(hidden)]
#[path = "../bluetooth/lib.rs"]
pub mod bluetooth;

#[cfg(feature = "webdriver")]
#[doc(hidden)]
#[path = "../webdriver_server/lib.rs"]
pub mod webdriver_server;

#[doc(hidden)]
#[path = "../shared/webxr/lib.rs"]
pub mod webxr_api;

#[doc(hidden)]
#[path = "../wakelock/lib.rs"]
pub mod wakelock;

#[doc(hidden)]
#[path = "../shared/paint/lib.rs"]
pub mod paint_api;

#[cfg(all(
    all(
        not(any(target_os = "android", target_env = "ohos")),
        any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )
    ),
    feature = "media-gstreamer"
))]
#[doc(hidden)]
#[path = "../media/backends/gstreamer/render-unix/lib.rs"]
pub mod media_gstreamer_render_unix;

#[doc(hidden)]
#[path = "../media/servo-media/lib.rs"]
pub mod media;

// OHOS embedders read resources themselves, so the baked-in reader is not
// registered there, as before it was a module of satellite.
#[cfg(any(
    all(feature = "baked-in-resources", not(target_env = "ohos")),
    feature = "test-util"
))]
#[doc(hidden)]
#[path = "../default-resources/lib.rs"]
pub mod default_resources;

#[cfg(feature = "bluetooth")]
#[doc(hidden)]
#[path = "../shared/bluetooth/lib.rs"]
pub mod bluetooth_traits;

#[cfg(feature = "webgpu")]
#[doc(hidden)]
#[path = "../shared/webgpu/lib.rs"]
pub mod webgpu_traits;

#[doc(hidden)]
#[path = "../shared/storage/lib.rs"]
pub mod storage_traits;

#[doc(hidden)]
#[path = "../profile/lib.rs"]
pub mod profile;

#[cfg(any(
    all(
        not(any(target_os = "android", target_env = "ohos")),
        feature = "media-gstreamer"
    ),
    all(
        all(
            not(any(target_os = "android", target_env = "ohos")),
            any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd"
            )
        ),
        feature = "media-gstreamer"
    )
))]
#[doc(hidden)]
#[path = "../media/backends/gstreamer/render/lib.rs"]
pub mod media_gstreamer_render;

#[doc(hidden)]
#[path = "../media/audio/lib.rs"]
pub mod media_audio;

#[doc(hidden)]
#[path = "../shared/fonts/lib.rs"]
pub mod fonts_traits;

#[doc(hidden)]
#[path = "../shared/embedder/lib.rs"]
pub mod embedder_traits;

#[doc(hidden)]
#[path = "../background_hang_monitor/lib.rs"]
pub mod background_hang_monitor;

// Expose our profile traits for embedders, so they can instrument their code, but don't
// add it as an official API.
#[doc(hidden)]
#[path = "../shared/profile/lib.rs"]
pub mod profile_traits;

#[doc(hidden)]
#[path = "../pixels/lib.rs"]
pub mod pixels;

#[doc(hidden)]
#[path = "../media/webrtc/lib.rs"]
pub mod media_webrtc;

#[doc(hidden)]
#[path = "../webrtc/lib.rs"]
pub mod webrtc;

#[doc(hidden)]
#[path = "../shared/speech/lib.rs"]
pub mod speech_traits;

#[doc(hidden)]
#[path = "../vedro/vedro/lib.rs"]
pub mod vedro;

#[doc(hidden)]
#[path = "../vedro/types/lib.rs"]
pub mod vedro_types;

#[doc(hidden)]
#[path = "../media/player/lib.rs"]
pub mod media_player;

#[doc(hidden)]
#[path = "../shared/background_hang_monitor/lib.rs"]
pub mod background_hang_monitor_api;

#[doc(hidden)]
#[path = "../xpath/src/lib.rs"]
pub mod xpath;

#[doc(hidden)]
#[path = "../url/lib.rs"]
pub mod url;

#[doc(hidden)]
#[path = "../timers/lib.rs"]
pub mod timers;

#[doc(hidden)]
#[path = "../media/streams/lib.rs"]
pub mod media_streams;

#[doc(hidden)]
#[path = "../media/traits/lib.rs"]
pub mod media_traits;

#[doc(hidden)]
#[path = "../geometry/lib.rs"]
pub mod geometry;

#[doc(hidden)]
#[path = "../shared/base/lib.rs"]
pub mod base;

#[doc(hidden)]
#[path = "../config/lib.rs"]
pub mod config;

#[doc(hidden)]
#[path = "../malloc_size_of/lib.rs"]
pub mod malloc_size_of;

#[doc(hidden)]
#[path = "../webvtt/src/lib.rs"]
pub mod webvtt;

#[doc(hidden)]
#[path = "../svg/lib.rs"]
pub mod svg;

#[doc(hidden)]
#[path = "../hyper_serde/lib.rs"]
pub mod hyper_serde;

#[doc(hidden)]
#[path = "../allocator/lib.rs"]
pub mod allocator;
