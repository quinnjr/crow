/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The public paths of `satellite` that embedders could name before the engine's
//! crates were merged into it: every `satellite::<path>` must still compile.
//!
//! Generated from `src/servo/lib.rs` and the `embedder_traits` glob it
//! re-exported, at the commit before the merge. One path changed on purpose:
//! `satellite::servo_tracing` is `satellite::tracing_macros`.

#![allow(unused_imports)]

mod path_0 {
    use satellite::accesskit;
}

mod path_1 {
    use satellite::UserScript;
}

mod path_2 {
    use satellite::submit_resource_reader;
}

mod path_3 {
    use satellite::CrxError;
}

mod path_4 {
    use satellite::ExtensionId;
}

mod path_5 {
    use satellite::ExtensionInstallError;
}

mod path_6 {
    use satellite::ExtensionManager;
}

mod path_7 {
    use satellite::ExtensionSummary;
}

mod path_8 {
    use satellite::ManifestError;
}

mod path_9 {
    use satellite::PackageError;
}

mod path_10 {
    use satellite::RegistryError;
}

mod path_11 {
    use satellite::RulesetError;
}

mod path_12 {
    use satellite::ZipError;
}

mod path_13 {
    use satellite::RgbaImage;
}

mod path_14 {
    use satellite::Code;
}

mod path_15 {
    use satellite::Key;
}

mod path_16 {
    use satellite::KeyState;
}

mod path_17 {
    use satellite::Location;
}

mod path_18 {
    use satellite::Modifiers;
}

mod path_19 {
    use satellite::NamedKey;
}

mod path_20 {
    use satellite::MediaGlApi;
}

mod path_21 {
    use satellite::MediaGlContext;
}

mod path_22 {
    use satellite::MediaNativeDisplay;
}

mod path_23 {
    use satellite::should_panic_hook_suppress_termination;
}

mod path_24 {
    use satellite::CookieSource;
}

mod path_25 {
    use satellite::is_reg_domain;
}

mod path_26 {
    use satellite::WebRenderDebugOption;
}

mod path_27 {
    use satellite::OffscreenRenderingContext;
}

mod path_28 {
    use satellite::RenderingContext;
}

mod path_29 {
    use satellite::SoftwareRenderingContext;
}

mod path_30 {
    use satellite::WindowRenderingContext;
}

mod path_31 {
    use satellite::profile_traits;
}

mod path_32 {
    use satellite::resources;
}

mod path_33 {
    use satellite::GenericSender;
}

mod path_34 {
    use satellite::WebViewId;
}

mod path_35 {
    use satellite::DiagnosticsLogging;
}

mod path_36 {
    use satellite::DiagnosticsLoggingOption;
}

mod path_37 {
    use satellite::Opts;
}

mod path_38 {
    use satellite::OutputOptions;
}

mod path_39 {
    use satellite::PrefValue;
}

mod path_40 {
    use satellite::Preferences;
}

mod path_41 {
    use satellite::UserAgentPlatform;
}

mod path_42 {
    use satellite::opts;
}

mod path_43 {
    use satellite::pref;
}

mod path_44 {
    use satellite::prefs;
}

mod path_45 {
    use satellite::DeviceIndependentIntRect;
}

mod path_46 {
    use satellite::DeviceIndependentPixel;
}

mod path_47 {
    use satellite::convert_rect_to_css_pixel;
}

mod path_48 {
    use satellite::tracing_macros;
}

mod path_49 {
    use satellite::ServoUrl;
}

mod path_50 {
    use satellite::Zero;
}

mod path_51 {
    use satellite::CSSPixel;
}

mod path_52 {
    use satellite::DeviceIntPoint;
}

mod path_53 {
    use satellite::DeviceIntRect;
}

mod path_54 {
    use satellite::DeviceIntSize;
}

mod path_55 {
    use satellite::DevicePixel;
}

mod path_56 {
    use satellite::DevicePoint;
}

mod path_57 {
    use satellite::DeviceVector2D;
}

mod path_58 {
    use satellite::ClipboardDelegate;
}

mod path_59 {
    use satellite::StringRequest;
}

#[cfg(feature = "gamepad")]
mod path_60 {
    use satellite::GamepadDelegate;
}

#[cfg(feature = "gamepad")]
mod path_61 {
    use satellite::GamepadHapticEffectRequest;
}

#[cfg(feature = "gamepad")]
mod path_62 {
    use satellite::GamepadHapticEffectRequestType;
}

mod path_63 {
    use satellite::GeolocationDelegate;
}

mod path_64 {
    use satellite::PositionRequest;
}

mod path_65 {
    use satellite::PositionWatch;
}

#[cfg(feature = "llm")]
mod path_66 {
    use satellite::LLM_PROCESS_FLAG;
}

#[cfg(feature = "llm")]
mod path_67 {
    use satellite::LlmConfig;
}

#[cfg(feature = "llm")]
mod path_68 {
    use satellite::LlmEvent;
}

#[cfg(feature = "llm")]
mod path_69 {
    use satellite::LlmLoadError;
}

#[cfg(feature = "llm")]
mod path_70 {
    use satellite::LlmProcess;
}

#[cfg(feature = "llm")]
mod path_71 {
    use satellite::run_llm_process;
}

mod path_72 {
    use satellite::CacheEntry;
}

mod path_73 {
    use satellite::NetworkManager;
}

#[cfg(feature = "multiprocess")]
mod path_74 {
    use satellite::run_content_process;
}

mod path_75 {
    use satellite::Servo;
}

mod path_76 {
    use satellite::ServoBuilder;
}

mod path_77 {
    use satellite::ServoDelegate;
}

mod path_78 {
    use satellite::ServoError;
}

mod path_79 {
    use satellite::SiteData;
}

mod path_80 {
    use satellite::SiteDataManager;
}

mod path_81 {
    use satellite::StorageType;
}

mod path_82 {
    use satellite::UserContentManager;
}

mod path_83 {
    use satellite::WebView;
}

mod path_84 {
    use satellite::WebViewBuilder;
}

mod path_85 {
    use satellite::AlertDialog;
}

mod path_86 {
    use satellite::AllowOrDenyRequest;
}

mod path_87 {
    use satellite::AuthenticationRequest;
}

mod path_88 {
    use satellite::BluetoothDeviceSelectionRequest;
}

mod path_89 {
    use satellite::ColorPicker;
}

mod path_90 {
    use satellite::ConfirmDialog;
}

mod path_91 {
    use satellite::ContextMenu;
}

mod path_92 {
    use satellite::CreateNewWebViewRequest;
}

mod path_93 {
    use satellite::EmbedderControl;
}

mod path_94 {
    use satellite::FilePicker;
}

mod path_95 {
    use satellite::InputMethodControl;
}

mod path_96 {
    use satellite::NavigationRequest;
}

mod path_97 {
    use satellite::PermissionRequest;
}

mod path_98 {
    use satellite::PromptDialog;
}

mod path_99 {
    use satellite::SelectElement;
}

mod path_100 {
    use satellite::SimpleDialog;
}

mod path_101 {
    use satellite::TooltipControl;
}

mod path_102 {
    use satellite::WebResourceLoad;
}

mod path_103 {
    use satellite::WebViewDelegate;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_104 {
    use satellite::webxr::GlWindow;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_105 {
    use satellite::webxr::GlWindowDiscovery;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_106 {
    use satellite::webxr::GlWindowMode;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_107 {
    use satellite::webxr::GlWindowRenderTarget;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_108 {
    use satellite::webxr::HeadlessMockDiscovery;
}

#[cfg(feature = "webxr")]
#[cfg(target_os = "windows")]
mod path_109 {
    use satellite::webxr::OpenXrAppInfo;
}

#[cfg(feature = "webxr")]
#[cfg(target_os = "windows")]
mod path_110 {
    use satellite::webxr::OpenXrDiscovery;
}

#[cfg(feature = "webxr")]
mod path_111 {
    use satellite::webxr::Discovery;
}

#[cfg(feature = "webxr")]
mod path_112 {
    use satellite::webxr::MainThreadRegistry;
}

#[cfg(feature = "webxr")]
mod path_113 {
    use satellite::webxr::WebXrRegistry;
}

mod path_114 {
    use satellite::protocol_handler::DoneChannel;
}

mod path_115 {
    use satellite::protocol_handler::FetchContext;
}

mod path_116 {
    use satellite::protocol_handler::FILE_CHUNK_SIZE;
}

mod path_117 {
    use satellite::protocol_handler::ProtocolHandler;
}

mod path_118 {
    use satellite::protocol_handler::ProtocolRegistry;
}

mod path_119 {
    use satellite::protocol_handler::RelativePos;
}

mod path_120 {
    use satellite::protocol_handler::HttpStatus;
}

mod path_121 {
    use satellite::protocol_handler::Request;
}

mod path_122 {
    use satellite::protocol_handler::Response;
}

mod path_123 {
    use satellite::protocol_handler::ResponseBody;
}

mod path_124 {
    use satellite::protocol_handler::NetworkError;
}

mod path_125 {
    use satellite::protocol_handler::ResourceFetchTiming;
}

mod path_126 {
    use satellite::protocol_handler::ProtocolHandlerRegistration;
}

mod path_127 {
    use satellite::embedder_controls;
}

mod path_128 {
    use satellite::geolocation;
}

mod path_129 {
    use satellite::input_events;
}

mod path_130 {
    use satellite::user_contents;
}

mod path_131 {
    use satellite::webdriver;
}

mod path_132 {
    use satellite::WebViewPoint;
}

mod path_133 {
    use satellite::WebViewRect;
}

mod path_134 {
    use satellite::WebViewVector;
}

mod path_135 {
    use satellite::Scroll;
}

mod path_136 {
    use satellite::ShutdownState;
}

mod path_137 {
    use satellite::Cursor;
}

mod path_138 {
    use satellite::EventLoopWaker;
}

mod path_139 {
    use satellite::GenericEmbedderProxy;
}

mod path_140 {
    use satellite::EmbedderProxy;
}

mod path_141 {
    use satellite::RefreshDriver;
}

mod path_142 {
    use satellite::AuthenticationResponse;
}

mod path_143 {
    use satellite::AllowOrDeny;
}

mod path_144 {
    use satellite::RegisterOrUnregister;
}

mod path_145 {
    use satellite::ProtocolHandlerUpdateRegistration;
}

mod path_146 {
    use satellite::ViewportDetails;
}

mod path_147 {
    use satellite::ScreenMetrics;
}

mod path_148 {
    use satellite::TraversalId;
}

mod path_149 {
    use satellite::PixelFormat;
}

mod path_150 {
    use satellite::Image;
}

mod path_151 {
    use satellite::ConsoleLogLevel;
}

mod path_152 {
    use satellite::BluetoothDeviceDescription;
}

mod path_153 {
    use satellite::PipelineRect;
}

mod path_154 {
    use satellite::EmbedderMsg;
}

mod path_155 {
    use satellite::MediaMetadata;
}

mod path_156 {
    use satellite::MediaSessionPlaybackState;
}

mod path_157 {
    use satellite::MediaPositionState;
}

mod path_158 {
    use satellite::MediaSessionEvent;
}

mod path_159 {
    use satellite::PermissionFeature;
}

mod path_160 {
    use satellite::InputMethodType;
}

mod path_161 {
    use satellite::DualRumbleEffectParams;
}

mod path_162 {
    use satellite::GamepadHapticEffectType;
}

mod path_163 {
    use satellite::WebResourceRequest;
}

mod path_164 {
    use satellite::WebResourceResponseMsg;
}

mod path_165 {
    use satellite::WebResourceResponse;
}

mod path_166 {
    use satellite::Theme;
}

mod path_167 {
    use satellite::MediaSessionActionType;
}

mod path_168 {
    use satellite::LoadStatus;
}

mod path_169 {
    use satellite::Notification;
}

mod path_170 {
    use satellite::NotificationAction;
}

mod path_171 {
    use satellite::ScreenGeometry;
}

mod path_172 {
    use satellite::UntrustedNodeAddress;
}

mod path_173 {
    use satellite::PaintHitTestResult;
}

mod path_174 {
    use satellite::AnimationState;
}

mod path_175 {
    use satellite::FocusSequenceNumber;
}

mod path_176 {
    use satellite::JavaScriptEvaluationId;
}

mod path_177 {
    use satellite::JSValue;
}

mod path_178 {
    use satellite::JavaScriptErrorInfo;
}

mod path_179 {
    use satellite::JavaScriptEvaluationResultSerializationError;
}

mod path_180 {
    use satellite::JavaScriptEvaluationError;
}

mod path_181 {
    use satellite::ScreenshotCaptureError;
}

mod path_182 {
    use satellite::RgbColor;
}

mod path_183 {
    use satellite::ScriptToEmbedderChan;
}

mod path_184 {
    use satellite::NewWebViewDetails;
}

mod path_185 {
    use satellite::UrlRequest;
}

mod path_186 {
    use satellite::WakeLockType;
}

mod path_187 {
    use satellite::WakeLockDelegate;
}

mod path_188 {
    use satellite::EmbedderControlId;
}

mod path_189 {
    use satellite::EmbedderControlRequest;
}

mod path_190 {
    use satellite::TooltipRequest;
}

mod path_191 {
    use satellite::SelectElementOption;
}

mod path_192 {
    use satellite::SelectElementOptionOrOptgroup;
}

mod path_193 {
    use satellite::ContextMenuRequest;
}

mod path_194 {
    use satellite::ContextMenuItem;
}

mod path_195 {
    use satellite::ContextMenuAction;
}

mod path_196 {
    use satellite::ContextMenuElementInformation;
}

mod path_197 {
    use satellite::InputMethodRequest;
}

mod path_198 {
    use satellite::FilterPattern;
}

mod path_199 {
    use satellite::FilePickerRequest;
}

mod path_200 {
    use satellite::SelectElementRequest;
}

mod path_201 {
    use satellite::EmbedderControlResponse;
}

mod path_202 {
    use satellite::SelectedFile;
}

mod path_203 {
    use satellite::SimpleDialogRequest;
}

mod path_204 {
    use satellite::AlertResponse;
}

mod path_205 {
    use satellite::ConfirmResponse;
}

mod path_206 {
    use satellite::PromptResponse;
}

mod path_207 {
    use satellite::GeolocationWatchId;
}

mod path_208 {
    use satellite::GeolocationRequestOptions;
}

mod path_209 {
    use satellite::GeolocationPositionData;
}

mod path_210 {
    use satellite::GeolocationErrorKind;
}

mod path_211 {
    use satellite::GeolocationError;
}

mod path_212 {
    use satellite::GeolocationResult;
}

mod path_213 {
    use satellite::InputEventId;
}

mod path_214 {
    use satellite::InputEventOutcome;
}

mod path_215 {
    use satellite::InputEvent;
}

mod path_216 {
    use satellite::InputEventAndId;
}

mod path_217 {
    use satellite::EditingDirection;
}

mod path_218 {
    use satellite::EditingMotion;
}

mod path_219 {
    use satellite::ModifySelection;
}

mod path_220 {
    use satellite::ClipboardAction;
}

mod path_221 {
    use satellite::EditingAction;
}

mod path_222 {
    use satellite::KeyboardEvent;
}

mod path_223 {
    use satellite::MouseButtonEvent;
}

mod path_224 {
    use satellite::MouseButton;
}

mod path_225 {
    use satellite::MouseButtonAction;
}

mod path_226 {
    use satellite::MouseMoveEvent;
}

mod path_227 {
    use satellite::MouseLeftViewportEvent;
}

mod path_228 {
    use satellite::TouchEventType;
}

mod path_229 {
    use satellite::TouchId;
}

mod path_230 {
    use satellite::TouchPointerType;
}

mod path_231 {
    use satellite::TouchEvent;
}

mod path_232 {
    use satellite::WheelMode;
}

mod path_233 {
    use satellite::WheelDelta;
}

mod path_234 {
    use satellite::WheelEvent;
}

mod path_235 {
    use satellite::ImeEvent;
}

mod path_236 {
    use satellite::GamepadIndex;
}

mod path_237 {
    use satellite::GamepadInputBounds;
}

mod path_238 {
    use satellite::GamepadSupportedHapticEffects;
}

mod path_239 {
    use satellite::GamepadEvent;
}

mod path_240 {
    use satellite::GamepadUpdateType;
}

mod path_241 {
    use satellite::WebDriverUserPrompt;
}

mod path_242 {
    use satellite::WebDriverUserPromptAction;
}

mod path_243 {
    use satellite::CustomHandlersAutomationMode;
}

mod path_244 {
    use satellite::NewWindowTypeHint;
}

mod path_245 {
    use satellite::WebDriverCommandMsg;
}

mod path_246 {
    use satellite::WebDriverScriptCommand;
}

mod path_247 {
    use satellite::WebDriverJSResult;
}

mod path_248 {
    use satellite::WebDriverFrameId;
}

mod path_249 {
    use satellite::WebDriverLoadStatus;
}

mod path_250 {
    use satellite::WebDriverLoadStatusMessage;
}

mod path_251 {
    use satellite::WebDriverSenders;
}

/// Each type the embedder_traits glob brings to the satellite root is that type, and
/// not another one a root item or import of the same name put in its place.
#[allow(dead_code)]
mod same_types {
    fn webviewpoint_(x: satellite::embedder_traits::WebViewPoint) -> satellite::WebViewPoint {
        x
    }
    fn webviewrect_(x: satellite::embedder_traits::WebViewRect) -> satellite::WebViewRect {
        x
    }
    fn webviewvector_(x: satellite::embedder_traits::WebViewVector) -> satellite::WebViewVector {
        x
    }
    fn scroll_(x: satellite::embedder_traits::Scroll) -> satellite::Scroll {
        x
    }
    fn shutdownstate_(x: satellite::embedder_traits::ShutdownState) -> satellite::ShutdownState {
        x
    }
    fn cursor_(x: satellite::embedder_traits::Cursor) -> satellite::Cursor {
        x
    }
    fn embedderproxy_(x: satellite::embedder_traits::EmbedderProxy) -> satellite::EmbedderProxy {
        x
    }
    fn authenticationresponse_(
        x: satellite::embedder_traits::AuthenticationResponse,
    ) -> satellite::AuthenticationResponse {
        x
    }
    fn allowordeny_(x: satellite::embedder_traits::AllowOrDeny) -> satellite::AllowOrDeny {
        x
    }
    fn registerorunregister_(
        x: satellite::embedder_traits::RegisterOrUnregister,
    ) -> satellite::RegisterOrUnregister {
        x
    }
    fn protocolhandlerupdateregistration_(
        x: satellite::embedder_traits::ProtocolHandlerUpdateRegistration,
    ) -> satellite::ProtocolHandlerUpdateRegistration {
        x
    }
    fn viewportdetails_(
        x: satellite::embedder_traits::ViewportDetails,
    ) -> satellite::ViewportDetails {
        x
    }
    fn screenmetrics_(x: satellite::embedder_traits::ScreenMetrics) -> satellite::ScreenMetrics {
        x
    }
    fn traversalid_(x: satellite::embedder_traits::TraversalId) -> satellite::TraversalId {
        x
    }
    fn pixelformat_(x: satellite::embedder_traits::PixelFormat) -> satellite::PixelFormat {
        x
    }
    fn image_(x: satellite::embedder_traits::Image) -> satellite::Image {
        x
    }
    fn consoleloglevel_(
        x: satellite::embedder_traits::ConsoleLogLevel,
    ) -> satellite::ConsoleLogLevel {
        x
    }
    fn bluetoothdevicedescription_(
        x: satellite::embedder_traits::BluetoothDeviceDescription,
    ) -> satellite::BluetoothDeviceDescription {
        x
    }
    fn pipelinerect_(x: satellite::embedder_traits::PipelineRect) -> satellite::PipelineRect {
        x
    }
    fn embeddermsg_(x: satellite::embedder_traits::EmbedderMsg) -> satellite::EmbedderMsg {
        x
    }
    fn mediametadata_(x: satellite::embedder_traits::MediaMetadata) -> satellite::MediaMetadata {
        x
    }
    fn mediasessionplaybackstate_(
        x: satellite::embedder_traits::MediaSessionPlaybackState,
    ) -> satellite::MediaSessionPlaybackState {
        x
    }
    fn mediapositionstate_(
        x: satellite::embedder_traits::MediaPositionState,
    ) -> satellite::MediaPositionState {
        x
    }
    fn mediasessionevent_(
        x: satellite::embedder_traits::MediaSessionEvent,
    ) -> satellite::MediaSessionEvent {
        x
    }
    fn permissionfeature_(
        x: satellite::embedder_traits::PermissionFeature,
    ) -> satellite::PermissionFeature {
        x
    }
    fn inputmethodtype_(
        x: satellite::embedder_traits::InputMethodType,
    ) -> satellite::InputMethodType {
        x
    }
    fn dualrumbleeffectparams_(
        x: satellite::embedder_traits::DualRumbleEffectParams,
    ) -> satellite::DualRumbleEffectParams {
        x
    }
    fn gamepadhapticeffecttype_(
        x: satellite::embedder_traits::GamepadHapticEffectType,
    ) -> satellite::GamepadHapticEffectType {
        x
    }
    fn webresourcerequest_(
        x: satellite::embedder_traits::WebResourceRequest,
    ) -> satellite::WebResourceRequest {
        x
    }
    fn webresourceresponsemsg_(
        x: satellite::embedder_traits::WebResourceResponseMsg,
    ) -> satellite::WebResourceResponseMsg {
        x
    }
    fn webresourceresponse_(
        x: satellite::embedder_traits::WebResourceResponse,
    ) -> satellite::WebResourceResponse {
        x
    }
    fn theme_(x: satellite::embedder_traits::Theme) -> satellite::Theme {
        x
    }
    fn mediasessionactiontype_(
        x: satellite::embedder_traits::MediaSessionActionType,
    ) -> satellite::MediaSessionActionType {
        x
    }
    fn loadstatus_(x: satellite::embedder_traits::LoadStatus) -> satellite::LoadStatus {
        x
    }
    fn notification_(x: satellite::embedder_traits::Notification) -> satellite::Notification {
        x
    }
    fn notificationaction_(
        x: satellite::embedder_traits::NotificationAction,
    ) -> satellite::NotificationAction {
        x
    }
    fn screengeometry_(x: satellite::embedder_traits::ScreenGeometry) -> satellite::ScreenGeometry {
        x
    }
    fn untrustednodeaddress_(
        x: satellite::embedder_traits::UntrustedNodeAddress,
    ) -> satellite::UntrustedNodeAddress {
        x
    }
    fn painthittestresult_(
        x: satellite::embedder_traits::PaintHitTestResult,
    ) -> satellite::PaintHitTestResult {
        x
    }
    fn animationstate_(x: satellite::embedder_traits::AnimationState) -> satellite::AnimationState {
        x
    }
    fn focussequencenumber_(
        x: satellite::embedder_traits::FocusSequenceNumber,
    ) -> satellite::FocusSequenceNumber {
        x
    }
    fn javascriptevaluationid_(
        x: satellite::embedder_traits::JavaScriptEvaluationId,
    ) -> satellite::JavaScriptEvaluationId {
        x
    }
    fn jsvalue_(x: satellite::embedder_traits::JSValue) -> satellite::JSValue {
        x
    }
    fn javascripterrorinfo_(
        x: satellite::embedder_traits::JavaScriptErrorInfo,
    ) -> satellite::JavaScriptErrorInfo {
        x
    }
    fn javascriptevaluationresultserializationerror_(
        x: satellite::embedder_traits::JavaScriptEvaluationResultSerializationError,
    ) -> satellite::JavaScriptEvaluationResultSerializationError {
        x
    }
    fn javascriptevaluationerror_(
        x: satellite::embedder_traits::JavaScriptEvaluationError,
    ) -> satellite::JavaScriptEvaluationError {
        x
    }
    fn screenshotcaptureerror_(
        x: satellite::embedder_traits::ScreenshotCaptureError,
    ) -> satellite::ScreenshotCaptureError {
        x
    }
    fn rgbcolor_(x: satellite::embedder_traits::RgbColor) -> satellite::RgbColor {
        x
    }
    fn scripttoembedderchan_(
        x: satellite::embedder_traits::ScriptToEmbedderChan,
    ) -> satellite::ScriptToEmbedderChan {
        x
    }
    fn newwebviewdetails_(
        x: satellite::embedder_traits::NewWebViewDetails,
    ) -> satellite::NewWebViewDetails {
        x
    }
    fn urlrequest_(x: satellite::embedder_traits::UrlRequest) -> satellite::UrlRequest {
        x
    }
    fn wakelocktype_(x: satellite::embedder_traits::WakeLockType) -> satellite::WakeLockType {
        x
    }
    fn embeddercontrolid_(
        x: satellite::embedder_traits::EmbedderControlId,
    ) -> satellite::EmbedderControlId {
        x
    }
    fn embeddercontrolrequest_(
        x: satellite::embedder_traits::EmbedderControlRequest,
    ) -> satellite::EmbedderControlRequest {
        x
    }
    fn tooltiprequest_(x: satellite::embedder_traits::TooltipRequest) -> satellite::TooltipRequest {
        x
    }
    fn selectelementoption_(
        x: satellite::embedder_traits::SelectElementOption,
    ) -> satellite::SelectElementOption {
        x
    }
    fn selectelementoptionoroptgroup_(
        x: satellite::embedder_traits::SelectElementOptionOrOptgroup,
    ) -> satellite::SelectElementOptionOrOptgroup {
        x
    }
    fn contextmenurequest_(
        x: satellite::embedder_traits::ContextMenuRequest,
    ) -> satellite::ContextMenuRequest {
        x
    }
    fn contextmenuitem_(
        x: satellite::embedder_traits::ContextMenuItem,
    ) -> satellite::ContextMenuItem {
        x
    }
    fn contextmenuaction_(
        x: satellite::embedder_traits::ContextMenuAction,
    ) -> satellite::ContextMenuAction {
        x
    }
    fn contextmenuelementinformation_(
        x: satellite::embedder_traits::ContextMenuElementInformation,
    ) -> satellite::ContextMenuElementInformation {
        x
    }
    fn inputmethodrequest_(
        x: satellite::embedder_traits::InputMethodRequest,
    ) -> satellite::InputMethodRequest {
        x
    }
    fn filterpattern_(x: satellite::embedder_traits::FilterPattern) -> satellite::FilterPattern {
        x
    }
    fn filepickerrequest_(
        x: satellite::embedder_traits::FilePickerRequest,
    ) -> satellite::FilePickerRequest {
        x
    }
    fn selectelementrequest_(
        x: satellite::embedder_traits::SelectElementRequest,
    ) -> satellite::SelectElementRequest {
        x
    }
    fn embeddercontrolresponse_(
        x: satellite::embedder_traits::EmbedderControlResponse,
    ) -> satellite::EmbedderControlResponse {
        x
    }
    fn selectedfile_(x: satellite::embedder_traits::SelectedFile) -> satellite::SelectedFile {
        x
    }
    fn simpledialogrequest_(
        x: satellite::embedder_traits::SimpleDialogRequest,
    ) -> satellite::SimpleDialogRequest {
        x
    }
    fn alertresponse_(x: satellite::embedder_traits::AlertResponse) -> satellite::AlertResponse {
        x
    }
    fn confirmresponse_(
        x: satellite::embedder_traits::ConfirmResponse,
    ) -> satellite::ConfirmResponse {
        x
    }
    fn promptresponse_(x: satellite::embedder_traits::PromptResponse) -> satellite::PromptResponse {
        x
    }
    fn geolocationwatchid_(
        x: satellite::embedder_traits::GeolocationWatchId,
    ) -> satellite::GeolocationWatchId {
        x
    }
    fn geolocationrequestoptions_(
        x: satellite::embedder_traits::GeolocationRequestOptions,
    ) -> satellite::GeolocationRequestOptions {
        x
    }
    fn geolocationpositiondata_(
        x: satellite::embedder_traits::GeolocationPositionData,
    ) -> satellite::GeolocationPositionData {
        x
    }
    fn geolocationerrorkind_(
        x: satellite::embedder_traits::GeolocationErrorKind,
    ) -> satellite::GeolocationErrorKind {
        x
    }
    fn geolocationerror_(
        x: satellite::embedder_traits::GeolocationError,
    ) -> satellite::GeolocationError {
        x
    }
    fn geolocationresult_(
        x: satellite::embedder_traits::GeolocationResult,
    ) -> satellite::GeolocationResult {
        x
    }
    fn inputeventid_(x: satellite::embedder_traits::InputEventId) -> satellite::InputEventId {
        x
    }
    fn inputeventoutcome_(
        x: satellite::embedder_traits::InputEventOutcome,
    ) -> satellite::InputEventOutcome {
        x
    }
    fn inputevent_(x: satellite::embedder_traits::InputEvent) -> satellite::InputEvent {
        x
    }
    fn inputeventandid_(
        x: satellite::embedder_traits::InputEventAndId,
    ) -> satellite::InputEventAndId {
        x
    }
    fn editingdirection_(
        x: satellite::embedder_traits::EditingDirection,
    ) -> satellite::EditingDirection {
        x
    }
    fn editingmotion_(x: satellite::embedder_traits::EditingMotion) -> satellite::EditingMotion {
        x
    }
    fn modifyselection_(
        x: satellite::embedder_traits::ModifySelection,
    ) -> satellite::ModifySelection {
        x
    }
    fn clipboardaction_(
        x: satellite::embedder_traits::ClipboardAction,
    ) -> satellite::ClipboardAction {
        x
    }
    fn editingaction_(x: satellite::embedder_traits::EditingAction) -> satellite::EditingAction {
        x
    }
    fn keyboardevent_(x: satellite::embedder_traits::KeyboardEvent) -> satellite::KeyboardEvent {
        x
    }
    fn mousebuttonevent_(
        x: satellite::embedder_traits::MouseButtonEvent,
    ) -> satellite::MouseButtonEvent {
        x
    }
    fn mousebutton_(x: satellite::embedder_traits::MouseButton) -> satellite::MouseButton {
        x
    }
    fn mousebuttonaction_(
        x: satellite::embedder_traits::MouseButtonAction,
    ) -> satellite::MouseButtonAction {
        x
    }
    fn mousemoveevent_(x: satellite::embedder_traits::MouseMoveEvent) -> satellite::MouseMoveEvent {
        x
    }
    fn mouseleftviewportevent_(
        x: satellite::embedder_traits::MouseLeftViewportEvent,
    ) -> satellite::MouseLeftViewportEvent {
        x
    }
    fn toucheventtype_(x: satellite::embedder_traits::TouchEventType) -> satellite::TouchEventType {
        x
    }
    fn touchid_(x: satellite::embedder_traits::TouchId) -> satellite::TouchId {
        x
    }
    fn touchpointertype_(
        x: satellite::embedder_traits::TouchPointerType,
    ) -> satellite::TouchPointerType {
        x
    }
    fn touchevent_(x: satellite::embedder_traits::TouchEvent) -> satellite::TouchEvent {
        x
    }
    fn wheelmode_(x: satellite::embedder_traits::WheelMode) -> satellite::WheelMode {
        x
    }
    fn wheeldelta_(x: satellite::embedder_traits::WheelDelta) -> satellite::WheelDelta {
        x
    }
    fn wheelevent_(x: satellite::embedder_traits::WheelEvent) -> satellite::WheelEvent {
        x
    }
    fn imeevent_(x: satellite::embedder_traits::ImeEvent) -> satellite::ImeEvent {
        x
    }
    fn gamepadindex_(x: satellite::embedder_traits::GamepadIndex) -> satellite::GamepadIndex {
        x
    }
    fn gamepadinputbounds_(
        x: satellite::embedder_traits::GamepadInputBounds,
    ) -> satellite::GamepadInputBounds {
        x
    }
    fn gamepadsupportedhapticeffects_(
        x: satellite::embedder_traits::GamepadSupportedHapticEffects,
    ) -> satellite::GamepadSupportedHapticEffects {
        x
    }
    fn gamepadevent_(x: satellite::embedder_traits::GamepadEvent) -> satellite::GamepadEvent {
        x
    }
    fn gamepadupdatetype_(
        x: satellite::embedder_traits::GamepadUpdateType,
    ) -> satellite::GamepadUpdateType {
        x
    }
    fn webdriveruserprompt_(
        x: satellite::embedder_traits::WebDriverUserPrompt,
    ) -> satellite::WebDriverUserPrompt {
        x
    }
    fn webdriveruserpromptaction_(
        x: satellite::embedder_traits::WebDriverUserPromptAction,
    ) -> satellite::WebDriverUserPromptAction {
        x
    }
    fn customhandlersautomationmode_(
        x: satellite::embedder_traits::CustomHandlersAutomationMode,
    ) -> satellite::CustomHandlersAutomationMode {
        x
    }
    fn newwindowtypehint_(
        x: satellite::embedder_traits::NewWindowTypeHint,
    ) -> satellite::NewWindowTypeHint {
        x
    }
    fn webdrivercommandmsg_(
        x: satellite::embedder_traits::WebDriverCommandMsg,
    ) -> satellite::WebDriverCommandMsg {
        x
    }
    fn webdriverscriptcommand_(
        x: satellite::embedder_traits::WebDriverScriptCommand,
    ) -> satellite::WebDriverScriptCommand {
        x
    }
    fn webdriverjsresult_(
        x: satellite::embedder_traits::WebDriverJSResult,
    ) -> satellite::WebDriverJSResult {
        x
    }
    fn webdriverframeid_(
        x: satellite::embedder_traits::WebDriverFrameId,
    ) -> satellite::WebDriverFrameId {
        x
    }
    fn webdriverloadstatus_(
        x: satellite::embedder_traits::WebDriverLoadStatus,
    ) -> satellite::WebDriverLoadStatus {
        x
    }
    fn webdriverloadstatusmessage_(
        x: satellite::embedder_traits::WebDriverLoadStatusMessage,
    ) -> satellite::WebDriverLoadStatusMessage {
        x
    }
    fn webdriversenders_(
        x: satellite::embedder_traits::WebDriverSenders,
    ) -> satellite::WebDriverSenders {
        x
    }
}

/// Names that `pub use embedder_traits::*` brought to the satellite root. A module
/// of satellite with one of these names would hide it without an error, because an
/// item declared in a module wins over one a glob imports.
const GLOB_NAMES: &[&str] = &[
    "AlertResponse",
    "AllowOrDeny",
    "AnimationState",
    "AuthenticationResponse",
    "BluetoothDeviceDescription",
    "ClipboardAction",
    "ConfirmResponse",
    "ConsoleLogLevel",
    "ContextMenuAction",
    "ContextMenuElementInformation",
    "ContextMenuItem",
    "ContextMenuRequest",
    "Cursor",
    "CustomHandlersAutomationMode",
    "DualRumbleEffectParams",
    "EditingAction",
    "EditingDirection",
    "EditingMotion",
    "EmbedderControlId",
    "EmbedderControlRequest",
    "EmbedderControlResponse",
    "EmbedderMsg",
    "EmbedderProxy",
    "EventLoopWaker",
    "FilePickerRequest",
    "FilterPattern",
    "FocusSequenceNumber",
    "GamepadEvent",
    "GamepadHapticEffectType",
    "GamepadIndex",
    "GamepadInputBounds",
    "GamepadSupportedHapticEffects",
    "GamepadUpdateType",
    "GenericEmbedderProxy",
    "GeolocationError",
    "GeolocationErrorKind",
    "GeolocationPositionData",
    "GeolocationRequestOptions",
    "GeolocationResult",
    "GeolocationWatchId",
    "Image",
    "ImeEvent",
    "InputEvent",
    "InputEventAndId",
    "InputEventId",
    "InputEventOutcome",
    "InputMethodRequest",
    "InputMethodType",
    "JSValue",
    "JavaScriptErrorInfo",
    "JavaScriptEvaluationError",
    "JavaScriptEvaluationId",
    "JavaScriptEvaluationResultSerializationError",
    "KeyboardEvent",
    "LoadStatus",
    "MediaMetadata",
    "MediaPositionState",
    "MediaSessionActionType",
    "MediaSessionEvent",
    "MediaSessionPlaybackState",
    "ModifySelection",
    "MouseButton",
    "MouseButtonAction",
    "MouseButtonEvent",
    "MouseLeftViewportEvent",
    "MouseMoveEvent",
    "NewWebViewDetails",
    "NewWindowTypeHint",
    "Notification",
    "NotificationAction",
    "PaintHitTestResult",
    "PermissionFeature",
    "PipelineRect",
    "PixelFormat",
    "PromptResponse",
    "ProtocolHandlerUpdateRegistration",
    "RefreshDriver",
    "RegisterOrUnregister",
    "RgbColor",
    "ScreenGeometry",
    "ScreenMetrics",
    "ScreenshotCaptureError",
    "ScriptToEmbedderChan",
    "Scroll",
    "SelectElementOption",
    "SelectElementOptionOrOptgroup",
    "SelectElementRequest",
    "SelectedFile",
    "ShutdownState",
    "SimpleDialogRequest",
    "Theme",
    "TooltipRequest",
    "TouchEvent",
    "TouchEventType",
    "TouchId",
    "TouchPointerType",
    "TraversalId",
    "UntrustedNodeAddress",
    "UrlRequest",
    "ViewportDetails",
    "WakeLockDelegate",
    "WakeLockType",
    "WebDriverCommandMsg",
    "WebDriverFrameId",
    "WebDriverJSResult",
    "WebDriverLoadStatus",
    "WebDriverLoadStatusMessage",
    "WebDriverScriptCommand",
    "WebDriverSenders",
    "WebDriverUserPrompt",
    "WebDriverUserPromptAction",
    "WebResourceRequest",
    "WebResourceResponse",
    "WebResourceResponseMsg",
    "WebViewPoint",
    "WebViewRect",
    "WebViewVector",
    "WheelDelta",
    "WheelEvent",
    "WheelMode",
];

#[test]
fn no_module_hides_a_name_from_the_embedder_traits_glob() {
    let lib = include_str!("../lib.rs");
    let modules: Vec<&str> = lib
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("pub mod "))
        .map(|rest| rest.trim_end_matches([';', ' ', '{']))
        .collect();
    let hidden: Vec<&&str> = GLOB_NAMES
        .iter()
        .filter(|name| modules.contains(name))
        .collect();
    assert!(
        hidden.is_empty(),
        "satellite modules hide names embedders use: {hidden:?}"
    );
}
