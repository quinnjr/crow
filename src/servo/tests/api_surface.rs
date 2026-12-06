/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The public paths of `crow` that embedders could name before the engine's
//! crates were merged into it: every `crow::<path>` must still compile.
//!
//! Generated from `src/servo/lib.rs` and the `embedder_traits` glob it
//! re-exported, at the commit before the merge. One path changed on purpose:
//! `crow::servo_tracing` is `crow::tracing_macros`.

#![allow(unused_imports)]

mod path_0 {
    use crow::accesskit;
}

mod path_1 {
    use crow::UserScript;
}

mod path_2 {
    use crow::submit_resource_reader;
}

mod path_3 {
    use crow::CrxError;
}

mod path_4 {
    use crow::ExtensionId;
}

mod path_5 {
    use crow::ExtensionInstallError;
}

mod path_6 {
    use crow::ExtensionManager;
}

mod path_7 {
    use crow::ExtensionSummary;
}

mod path_8 {
    use crow::ManifestError;
}

mod path_9 {
    use crow::PackageError;
}

mod path_10 {
    use crow::RegistryError;
}

mod path_11 {
    use crow::RulesetError;
}

mod path_12 {
    use crow::ZipError;
}

mod path_13 {
    use crow::RgbaImage;
}

mod path_14 {
    use crow::Code;
}

mod path_15 {
    use crow::Key;
}

mod path_16 {
    use crow::KeyState;
}

mod path_17 {
    use crow::Location;
}

mod path_18 {
    use crow::Modifiers;
}

mod path_19 {
    use crow::NamedKey;
}

mod path_20 {
    use crow::MediaGlApi;
}

mod path_21 {
    use crow::MediaGlContext;
}

mod path_22 {
    use crow::MediaNativeDisplay;
}

mod path_23 {
    use crow::should_panic_hook_suppress_termination;
}

mod path_24 {
    use crow::CookieSource;
}

mod path_25 {
    use crow::is_reg_domain;
}

mod path_26 {
    use crow::WebRenderDebugOption;
}

mod path_27 {
    use crow::OffscreenRenderingContext;
}

mod path_28 {
    use crow::RenderingContext;
}

mod path_29 {
    use crow::SoftwareRenderingContext;
}

mod path_30 {
    use crow::WindowRenderingContext;
}

mod path_31 {
    use crow::profile_traits;
}

mod path_32 {
    use crow::resources;
}

mod path_33 {
    use crow::GenericSender;
}

mod path_34 {
    use crow::WebViewId;
}

mod path_35 {
    use crow::DiagnosticsLogging;
}

mod path_36 {
    use crow::DiagnosticsLoggingOption;
}

mod path_37 {
    use crow::Opts;
}

mod path_38 {
    use crow::OutputOptions;
}

mod path_39 {
    use crow::PrefValue;
}

mod path_40 {
    use crow::Preferences;
}

mod path_41 {
    use crow::UserAgentPlatform;
}

mod path_42 {
    use crow::opts;
}

mod path_43 {
    use crow::pref;
}

mod path_44 {
    use crow::prefs;
}

mod path_45 {
    use crow::DeviceIndependentIntRect;
}

mod path_46 {
    use crow::DeviceIndependentPixel;
}

mod path_47 {
    use crow::convert_rect_to_css_pixel;
}

mod path_48 {
    use crow::tracing_macros;
}

mod path_49 {
    use crow::ServoUrl;
}

mod path_50 {
    use crow::Zero;
}

mod path_51 {
    use crow::CSSPixel;
}

mod path_52 {
    use crow::DeviceIntPoint;
}

mod path_53 {
    use crow::DeviceIntRect;
}

mod path_54 {
    use crow::DeviceIntSize;
}

mod path_55 {
    use crow::DevicePixel;
}

mod path_56 {
    use crow::DevicePoint;
}

mod path_57 {
    use crow::DeviceVector2D;
}

mod path_58 {
    use crow::ClipboardDelegate;
}

mod path_59 {
    use crow::StringRequest;
}

#[cfg(feature = "gamepad")]
mod path_60 {
    use crow::GamepadDelegate;
}

#[cfg(feature = "gamepad")]
mod path_61 {
    use crow::GamepadHapticEffectRequest;
}

#[cfg(feature = "gamepad")]
mod path_62 {
    use crow::GamepadHapticEffectRequestType;
}

mod path_63 {
    use crow::GeolocationDelegate;
}

mod path_64 {
    use crow::PositionRequest;
}

mod path_65 {
    use crow::PositionWatch;
}

#[cfg(feature = "llm")]
mod path_66 {
    use crow::LLM_PROCESS_FLAG;
}

#[cfg(feature = "llm")]
mod path_67 {
    use crow::LlmConfig;
}

#[cfg(feature = "llm")]
mod path_68 {
    use crow::LlmEvent;
}

#[cfg(feature = "llm")]
mod path_69 {
    use crow::LlmLoadError;
}

#[cfg(feature = "llm")]
mod path_70 {
    use crow::LlmProcess;
}

#[cfg(feature = "llm")]
mod path_71 {
    use crow::run_llm_process;
}

mod path_72 {
    use crow::CacheEntry;
}

mod path_73 {
    use crow::NetworkManager;
}

#[cfg(feature = "multiprocess")]
mod path_74 {
    use crow::run_content_process;
}

mod path_75 {
    use crow::Servo;
}

mod path_76 {
    use crow::ServoBuilder;
}

mod path_77 {
    use crow::ServoDelegate;
}

mod path_78 {
    use crow::ServoError;
}

mod path_79 {
    use crow::SiteData;
}

mod path_80 {
    use crow::SiteDataManager;
}

mod path_81 {
    use crow::StorageType;
}

mod path_82 {
    use crow::UserContentManager;
}

mod path_83 {
    use crow::WebView;
}

mod path_84 {
    use crow::WebViewBuilder;
}

mod path_85 {
    use crow::AlertDialog;
}

mod path_86 {
    use crow::AllowOrDenyRequest;
}

mod path_87 {
    use crow::AuthenticationRequest;
}

mod path_88 {
    use crow::BluetoothDeviceSelectionRequest;
}

mod path_89 {
    use crow::ColorPicker;
}

mod path_90 {
    use crow::ConfirmDialog;
}

mod path_91 {
    use crow::ContextMenu;
}

mod path_92 {
    use crow::CreateNewWebViewRequest;
}

mod path_93 {
    use crow::EmbedderControl;
}

mod path_94 {
    use crow::FilePicker;
}

mod path_95 {
    use crow::InputMethodControl;
}

mod path_96 {
    use crow::NavigationRequest;
}

mod path_97 {
    use crow::PermissionRequest;
}

mod path_98 {
    use crow::PromptDialog;
}

mod path_99 {
    use crow::SelectElement;
}

mod path_100 {
    use crow::SimpleDialog;
}

mod path_101 {
    use crow::TooltipControl;
}

mod path_102 {
    use crow::WebResourceLoad;
}

mod path_103 {
    use crow::WebViewDelegate;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_104 {
    use crow::webxr::GlWindow;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_105 {
    use crow::webxr::GlWindowDiscovery;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_106 {
    use crow::webxr::GlWindowMode;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_107 {
    use crow::webxr::GlWindowRenderTarget;
}

#[cfg(feature = "webxr")]
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod path_108 {
    use crow::webxr::HeadlessMockDiscovery;
}

#[cfg(feature = "webxr")]
#[cfg(target_os = "windows")]
mod path_109 {
    use crow::webxr::OpenXrAppInfo;
}

#[cfg(feature = "webxr")]
#[cfg(target_os = "windows")]
mod path_110 {
    use crow::webxr::OpenXrDiscovery;
}

#[cfg(feature = "webxr")]
mod path_111 {
    use crow::webxr::Discovery;
}

#[cfg(feature = "webxr")]
mod path_112 {
    use crow::webxr::MainThreadRegistry;
}

#[cfg(feature = "webxr")]
mod path_113 {
    use crow::webxr::WebXrRegistry;
}

mod path_114 {
    use crow::protocol_handler::DoneChannel;
}

mod path_115 {
    use crow::protocol_handler::FetchContext;
}

mod path_116 {
    use crow::protocol_handler::FILE_CHUNK_SIZE;
}

mod path_117 {
    use crow::protocol_handler::ProtocolHandler;
}

mod path_118 {
    use crow::protocol_handler::ProtocolRegistry;
}

mod path_119 {
    use crow::protocol_handler::RelativePos;
}

mod path_120 {
    use crow::protocol_handler::HttpStatus;
}

mod path_121 {
    use crow::protocol_handler::Request;
}

mod path_122 {
    use crow::protocol_handler::Response;
}

mod path_123 {
    use crow::protocol_handler::ResponseBody;
}

mod path_124 {
    use crow::protocol_handler::NetworkError;
}

mod path_125 {
    use crow::protocol_handler::ResourceFetchTiming;
}

mod path_126 {
    use crow::protocol_handler::ProtocolHandlerRegistration;
}

mod path_127 {
    use crow::embedder_controls;
}

mod path_128 {
    use crow::geolocation;
}

mod path_129 {
    use crow::input_events;
}

mod path_130 {
    use crow::user_contents;
}

mod path_131 {
    use crow::webdriver;
}

mod path_132 {
    use crow::WebViewPoint;
}

mod path_133 {
    use crow::WebViewRect;
}

mod path_134 {
    use crow::WebViewVector;
}

mod path_135 {
    use crow::Scroll;
}

mod path_136 {
    use crow::ShutdownState;
}

mod path_137 {
    use crow::Cursor;
}

mod path_138 {
    use crow::EventLoopWaker;
}

mod path_139 {
    use crow::GenericEmbedderProxy;
}

mod path_140 {
    use crow::EmbedderProxy;
}

mod path_141 {
    use crow::RefreshDriver;
}

mod path_142 {
    use crow::AuthenticationResponse;
}

mod path_143 {
    use crow::AllowOrDeny;
}

mod path_144 {
    use crow::RegisterOrUnregister;
}

mod path_145 {
    use crow::ProtocolHandlerUpdateRegistration;
}

mod path_146 {
    use crow::ViewportDetails;
}

mod path_147 {
    use crow::ScreenMetrics;
}

mod path_148 {
    use crow::TraversalId;
}

mod path_149 {
    use crow::PixelFormat;
}

mod path_150 {
    use crow::Image;
}

mod path_151 {
    use crow::ConsoleLogLevel;
}

mod path_152 {
    use crow::BluetoothDeviceDescription;
}

mod path_153 {
    use crow::PipelineRect;
}

mod path_154 {
    use crow::EmbedderMsg;
}

mod path_155 {
    use crow::MediaMetadata;
}

mod path_156 {
    use crow::MediaSessionPlaybackState;
}

mod path_157 {
    use crow::MediaPositionState;
}

mod path_158 {
    use crow::MediaSessionEvent;
}

mod path_159 {
    use crow::PermissionFeature;
}

mod path_160 {
    use crow::InputMethodType;
}

mod path_161 {
    use crow::DualRumbleEffectParams;
}

mod path_162 {
    use crow::GamepadHapticEffectType;
}

mod path_163 {
    use crow::WebResourceRequest;
}

mod path_164 {
    use crow::WebResourceResponseMsg;
}

mod path_165 {
    use crow::WebResourceResponse;
}

mod path_166 {
    use crow::Theme;
}

mod path_167 {
    use crow::MediaSessionActionType;
}

mod path_168 {
    use crow::LoadStatus;
}

mod path_169 {
    use crow::Notification;
}

mod path_170 {
    use crow::NotificationAction;
}

mod path_171 {
    use crow::ScreenGeometry;
}

mod path_172 {
    use crow::UntrustedNodeAddress;
}

mod path_173 {
    use crow::PaintHitTestResult;
}

mod path_174 {
    use crow::AnimationState;
}

mod path_175 {
    use crow::FocusSequenceNumber;
}

mod path_176 {
    use crow::JavaScriptEvaluationId;
}

mod path_177 {
    use crow::JSValue;
}

mod path_178 {
    use crow::JavaScriptErrorInfo;
}

mod path_179 {
    use crow::JavaScriptEvaluationResultSerializationError;
}

mod path_180 {
    use crow::JavaScriptEvaluationError;
}

mod path_181 {
    use crow::ScreenshotCaptureError;
}

mod path_182 {
    use crow::RgbColor;
}

mod path_183 {
    use crow::ScriptToEmbedderChan;
}

mod path_184 {
    use crow::NewWebViewDetails;
}

mod path_185 {
    use crow::UrlRequest;
}

mod path_186 {
    use crow::WakeLockType;
}

mod path_187 {
    use crow::WakeLockDelegate;
}

mod path_188 {
    use crow::EmbedderControlId;
}

mod path_189 {
    use crow::EmbedderControlRequest;
}

mod path_190 {
    use crow::TooltipRequest;
}

mod path_191 {
    use crow::SelectElementOption;
}

mod path_192 {
    use crow::SelectElementOptionOrOptgroup;
}

mod path_193 {
    use crow::ContextMenuRequest;
}

mod path_194 {
    use crow::ContextMenuItem;
}

mod path_195 {
    use crow::ContextMenuAction;
}

mod path_196 {
    use crow::ContextMenuElementInformation;
}

mod path_197 {
    use crow::InputMethodRequest;
}

mod path_198 {
    use crow::FilterPattern;
}

mod path_199 {
    use crow::FilePickerRequest;
}

mod path_200 {
    use crow::SelectElementRequest;
}

mod path_201 {
    use crow::EmbedderControlResponse;
}

mod path_202 {
    use crow::SelectedFile;
}

mod path_203 {
    use crow::SimpleDialogRequest;
}

mod path_204 {
    use crow::AlertResponse;
}

mod path_205 {
    use crow::ConfirmResponse;
}

mod path_206 {
    use crow::PromptResponse;
}

mod path_207 {
    use crow::GeolocationWatchId;
}

mod path_208 {
    use crow::GeolocationRequestOptions;
}

mod path_209 {
    use crow::GeolocationPositionData;
}

mod path_210 {
    use crow::GeolocationErrorKind;
}

mod path_211 {
    use crow::GeolocationError;
}

mod path_212 {
    use crow::GeolocationResult;
}

mod path_213 {
    use crow::InputEventId;
}

mod path_214 {
    use crow::InputEventOutcome;
}

mod path_215 {
    use crow::InputEvent;
}

mod path_216 {
    use crow::InputEventAndId;
}

mod path_217 {
    use crow::EditingDirection;
}

mod path_218 {
    use crow::EditingMotion;
}

mod path_219 {
    use crow::ModifySelection;
}

mod path_220 {
    use crow::ClipboardAction;
}

mod path_221 {
    use crow::EditingAction;
}

mod path_222 {
    use crow::KeyboardEvent;
}

mod path_223 {
    use crow::MouseButtonEvent;
}

mod path_224 {
    use crow::MouseButton;
}

mod path_225 {
    use crow::MouseButtonAction;
}

mod path_226 {
    use crow::MouseMoveEvent;
}

mod path_227 {
    use crow::MouseLeftViewportEvent;
}

mod path_228 {
    use crow::TouchEventType;
}

mod path_229 {
    use crow::TouchId;
}

mod path_230 {
    use crow::TouchPointerType;
}

mod path_231 {
    use crow::TouchEvent;
}

mod path_232 {
    use crow::WheelMode;
}

mod path_233 {
    use crow::WheelDelta;
}

mod path_234 {
    use crow::WheelEvent;
}

mod path_235 {
    use crow::ImeEvent;
}

mod path_236 {
    use crow::GamepadIndex;
}

mod path_237 {
    use crow::GamepadInputBounds;
}

mod path_238 {
    use crow::GamepadSupportedHapticEffects;
}

mod path_239 {
    use crow::GamepadEvent;
}

mod path_240 {
    use crow::GamepadUpdateType;
}

mod path_241 {
    use crow::WebDriverUserPrompt;
}

mod path_242 {
    use crow::WebDriverUserPromptAction;
}

mod path_243 {
    use crow::CustomHandlersAutomationMode;
}

mod path_244 {
    use crow::NewWindowTypeHint;
}

mod path_245 {
    use crow::WebDriverCommandMsg;
}

mod path_246 {
    use crow::WebDriverScriptCommand;
}

mod path_247 {
    use crow::WebDriverJSResult;
}

mod path_248 {
    use crow::WebDriverFrameId;
}

mod path_249 {
    use crow::WebDriverLoadStatus;
}

mod path_250 {
    use crow::WebDriverLoadStatusMessage;
}

mod path_251 {
    use crow::WebDriverSenders;
}

/// Each type the embedder_traits glob brings to the crow root is that type, and
/// not another one a root item or import of the same name put in its place.
#[allow(dead_code)]
mod same_types {
    fn webviewpoint_(x: crow::embedder_traits::WebViewPoint) -> crow::WebViewPoint {
        x
    }
    fn webviewrect_(x: crow::embedder_traits::WebViewRect) -> crow::WebViewRect {
        x
    }
    fn webviewvector_(x: crow::embedder_traits::WebViewVector) -> crow::WebViewVector {
        x
    }
    fn scroll_(x: crow::embedder_traits::Scroll) -> crow::Scroll {
        x
    }
    fn shutdownstate_(x: crow::embedder_traits::ShutdownState) -> crow::ShutdownState {
        x
    }
    fn cursor_(x: crow::embedder_traits::Cursor) -> crow::Cursor {
        x
    }
    fn embedderproxy_(x: crow::embedder_traits::EmbedderProxy) -> crow::EmbedderProxy {
        x
    }
    fn authenticationresponse_(
        x: crow::embedder_traits::AuthenticationResponse,
    ) -> crow::AuthenticationResponse {
        x
    }
    fn allowordeny_(x: crow::embedder_traits::AllowOrDeny) -> crow::AllowOrDeny {
        x
    }
    fn registerorunregister_(
        x: crow::embedder_traits::RegisterOrUnregister,
    ) -> crow::RegisterOrUnregister {
        x
    }
    fn protocolhandlerupdateregistration_(
        x: crow::embedder_traits::ProtocolHandlerUpdateRegistration,
    ) -> crow::ProtocolHandlerUpdateRegistration {
        x
    }
    fn viewportdetails_(x: crow::embedder_traits::ViewportDetails) -> crow::ViewportDetails {
        x
    }
    fn screenmetrics_(x: crow::embedder_traits::ScreenMetrics) -> crow::ScreenMetrics {
        x
    }
    fn traversalid_(x: crow::embedder_traits::TraversalId) -> crow::TraversalId {
        x
    }
    fn pixelformat_(x: crow::embedder_traits::PixelFormat) -> crow::PixelFormat {
        x
    }
    fn image_(x: crow::embedder_traits::Image) -> crow::Image {
        x
    }
    fn consoleloglevel_(x: crow::embedder_traits::ConsoleLogLevel) -> crow::ConsoleLogLevel {
        x
    }
    fn bluetoothdevicedescription_(
        x: crow::embedder_traits::BluetoothDeviceDescription,
    ) -> crow::BluetoothDeviceDescription {
        x
    }
    fn pipelinerect_(x: crow::embedder_traits::PipelineRect) -> crow::PipelineRect {
        x
    }
    fn embeddermsg_(x: crow::embedder_traits::EmbedderMsg) -> crow::EmbedderMsg {
        x
    }
    fn mediametadata_(x: crow::embedder_traits::MediaMetadata) -> crow::MediaMetadata {
        x
    }
    fn mediasessionplaybackstate_(
        x: crow::embedder_traits::MediaSessionPlaybackState,
    ) -> crow::MediaSessionPlaybackState {
        x
    }
    fn mediapositionstate_(
        x: crow::embedder_traits::MediaPositionState,
    ) -> crow::MediaPositionState {
        x
    }
    fn mediasessionevent_(x: crow::embedder_traits::MediaSessionEvent) -> crow::MediaSessionEvent {
        x
    }
    fn permissionfeature_(x: crow::embedder_traits::PermissionFeature) -> crow::PermissionFeature {
        x
    }
    fn inputmethodtype_(x: crow::embedder_traits::InputMethodType) -> crow::InputMethodType {
        x
    }
    fn dualrumbleeffectparams_(
        x: crow::embedder_traits::DualRumbleEffectParams,
    ) -> crow::DualRumbleEffectParams {
        x
    }
    fn gamepadhapticeffecttype_(
        x: crow::embedder_traits::GamepadHapticEffectType,
    ) -> crow::GamepadHapticEffectType {
        x
    }
    fn webresourcerequest_(
        x: crow::embedder_traits::WebResourceRequest,
    ) -> crow::WebResourceRequest {
        x
    }
    fn webresourceresponsemsg_(
        x: crow::embedder_traits::WebResourceResponseMsg,
    ) -> crow::WebResourceResponseMsg {
        x
    }
    fn webresourceresponse_(
        x: crow::embedder_traits::WebResourceResponse,
    ) -> crow::WebResourceResponse {
        x
    }
    fn theme_(x: crow::embedder_traits::Theme) -> crow::Theme {
        x
    }
    fn mediasessionactiontype_(
        x: crow::embedder_traits::MediaSessionActionType,
    ) -> crow::MediaSessionActionType {
        x
    }
    fn loadstatus_(x: crow::embedder_traits::LoadStatus) -> crow::LoadStatus {
        x
    }
    fn notification_(x: crow::embedder_traits::Notification) -> crow::Notification {
        x
    }
    fn notificationaction_(
        x: crow::embedder_traits::NotificationAction,
    ) -> crow::NotificationAction {
        x
    }
    fn screengeometry_(x: crow::embedder_traits::ScreenGeometry) -> crow::ScreenGeometry {
        x
    }
    fn untrustednodeaddress_(
        x: crow::embedder_traits::UntrustedNodeAddress,
    ) -> crow::UntrustedNodeAddress {
        x
    }
    fn painthittestresult_(
        x: crow::embedder_traits::PaintHitTestResult,
    ) -> crow::PaintHitTestResult {
        x
    }
    fn animationstate_(x: crow::embedder_traits::AnimationState) -> crow::AnimationState {
        x
    }
    fn focussequencenumber_(
        x: crow::embedder_traits::FocusSequenceNumber,
    ) -> crow::FocusSequenceNumber {
        x
    }
    fn javascriptevaluationid_(
        x: crow::embedder_traits::JavaScriptEvaluationId,
    ) -> crow::JavaScriptEvaluationId {
        x
    }
    fn jsvalue_(x: crow::embedder_traits::JSValue) -> crow::JSValue {
        x
    }
    fn javascripterrorinfo_(
        x: crow::embedder_traits::JavaScriptErrorInfo,
    ) -> crow::JavaScriptErrorInfo {
        x
    }
    fn javascriptevaluationresultserializationerror_(
        x: crow::embedder_traits::JavaScriptEvaluationResultSerializationError,
    ) -> crow::JavaScriptEvaluationResultSerializationError {
        x
    }
    fn javascriptevaluationerror_(
        x: crow::embedder_traits::JavaScriptEvaluationError,
    ) -> crow::JavaScriptEvaluationError {
        x
    }
    fn screenshotcaptureerror_(
        x: crow::embedder_traits::ScreenshotCaptureError,
    ) -> crow::ScreenshotCaptureError {
        x
    }
    fn rgbcolor_(x: crow::embedder_traits::RgbColor) -> crow::RgbColor {
        x
    }
    fn scripttoembedderchan_(
        x: crow::embedder_traits::ScriptToEmbedderChan,
    ) -> crow::ScriptToEmbedderChan {
        x
    }
    fn newwebviewdetails_(x: crow::embedder_traits::NewWebViewDetails) -> crow::NewWebViewDetails {
        x
    }
    fn urlrequest_(x: crow::embedder_traits::UrlRequest) -> crow::UrlRequest {
        x
    }
    fn wakelocktype_(x: crow::embedder_traits::WakeLockType) -> crow::WakeLockType {
        x
    }
    fn embeddercontrolid_(x: crow::embedder_traits::EmbedderControlId) -> crow::EmbedderControlId {
        x
    }
    fn embeddercontrolrequest_(
        x: crow::embedder_traits::EmbedderControlRequest,
    ) -> crow::EmbedderControlRequest {
        x
    }
    fn tooltiprequest_(x: crow::embedder_traits::TooltipRequest) -> crow::TooltipRequest {
        x
    }
    fn selectelementoption_(
        x: crow::embedder_traits::SelectElementOption,
    ) -> crow::SelectElementOption {
        x
    }
    fn selectelementoptionoroptgroup_(
        x: crow::embedder_traits::SelectElementOptionOrOptgroup,
    ) -> crow::SelectElementOptionOrOptgroup {
        x
    }
    fn contextmenurequest_(
        x: crow::embedder_traits::ContextMenuRequest,
    ) -> crow::ContextMenuRequest {
        x
    }
    fn contextmenuitem_(x: crow::embedder_traits::ContextMenuItem) -> crow::ContextMenuItem {
        x
    }
    fn contextmenuaction_(x: crow::embedder_traits::ContextMenuAction) -> crow::ContextMenuAction {
        x
    }
    fn contextmenuelementinformation_(
        x: crow::embedder_traits::ContextMenuElementInformation,
    ) -> crow::ContextMenuElementInformation {
        x
    }
    fn inputmethodrequest_(
        x: crow::embedder_traits::InputMethodRequest,
    ) -> crow::InputMethodRequest {
        x
    }
    fn filterpattern_(x: crow::embedder_traits::FilterPattern) -> crow::FilterPattern {
        x
    }
    fn filepickerrequest_(x: crow::embedder_traits::FilePickerRequest) -> crow::FilePickerRequest {
        x
    }
    fn selectelementrequest_(
        x: crow::embedder_traits::SelectElementRequest,
    ) -> crow::SelectElementRequest {
        x
    }
    fn embeddercontrolresponse_(
        x: crow::embedder_traits::EmbedderControlResponse,
    ) -> crow::EmbedderControlResponse {
        x
    }
    fn selectedfile_(x: crow::embedder_traits::SelectedFile) -> crow::SelectedFile {
        x
    }
    fn simpledialogrequest_(
        x: crow::embedder_traits::SimpleDialogRequest,
    ) -> crow::SimpleDialogRequest {
        x
    }
    fn alertresponse_(x: crow::embedder_traits::AlertResponse) -> crow::AlertResponse {
        x
    }
    fn confirmresponse_(x: crow::embedder_traits::ConfirmResponse) -> crow::ConfirmResponse {
        x
    }
    fn promptresponse_(x: crow::embedder_traits::PromptResponse) -> crow::PromptResponse {
        x
    }
    fn geolocationwatchid_(
        x: crow::embedder_traits::GeolocationWatchId,
    ) -> crow::GeolocationWatchId {
        x
    }
    fn geolocationrequestoptions_(
        x: crow::embedder_traits::GeolocationRequestOptions,
    ) -> crow::GeolocationRequestOptions {
        x
    }
    fn geolocationpositiondata_(
        x: crow::embedder_traits::GeolocationPositionData,
    ) -> crow::GeolocationPositionData {
        x
    }
    fn geolocationerrorkind_(
        x: crow::embedder_traits::GeolocationErrorKind,
    ) -> crow::GeolocationErrorKind {
        x
    }
    fn geolocationerror_(x: crow::embedder_traits::GeolocationError) -> crow::GeolocationError {
        x
    }
    fn geolocationresult_(x: crow::embedder_traits::GeolocationResult) -> crow::GeolocationResult {
        x
    }
    fn inputeventid_(x: crow::embedder_traits::InputEventId) -> crow::InputEventId {
        x
    }
    fn inputeventoutcome_(x: crow::embedder_traits::InputEventOutcome) -> crow::InputEventOutcome {
        x
    }
    fn inputevent_(x: crow::embedder_traits::InputEvent) -> crow::InputEvent {
        x
    }
    fn inputeventandid_(x: crow::embedder_traits::InputEventAndId) -> crow::InputEventAndId {
        x
    }
    fn editingdirection_(x: crow::embedder_traits::EditingDirection) -> crow::EditingDirection {
        x
    }
    fn editingmotion_(x: crow::embedder_traits::EditingMotion) -> crow::EditingMotion {
        x
    }
    fn modifyselection_(x: crow::embedder_traits::ModifySelection) -> crow::ModifySelection {
        x
    }
    fn clipboardaction_(x: crow::embedder_traits::ClipboardAction) -> crow::ClipboardAction {
        x
    }
    fn editingaction_(x: crow::embedder_traits::EditingAction) -> crow::EditingAction {
        x
    }
    fn keyboardevent_(x: crow::embedder_traits::KeyboardEvent) -> crow::KeyboardEvent {
        x
    }
    fn mousebuttonevent_(x: crow::embedder_traits::MouseButtonEvent) -> crow::MouseButtonEvent {
        x
    }
    fn mousebutton_(x: crow::embedder_traits::MouseButton) -> crow::MouseButton {
        x
    }
    fn mousebuttonaction_(x: crow::embedder_traits::MouseButtonAction) -> crow::MouseButtonAction {
        x
    }
    fn mousemoveevent_(x: crow::embedder_traits::MouseMoveEvent) -> crow::MouseMoveEvent {
        x
    }
    fn mouseleftviewportevent_(
        x: crow::embedder_traits::MouseLeftViewportEvent,
    ) -> crow::MouseLeftViewportEvent {
        x
    }
    fn toucheventtype_(x: crow::embedder_traits::TouchEventType) -> crow::TouchEventType {
        x
    }
    fn touchid_(x: crow::embedder_traits::TouchId) -> crow::TouchId {
        x
    }
    fn touchpointertype_(x: crow::embedder_traits::TouchPointerType) -> crow::TouchPointerType {
        x
    }
    fn touchevent_(x: crow::embedder_traits::TouchEvent) -> crow::TouchEvent {
        x
    }
    fn wheelmode_(x: crow::embedder_traits::WheelMode) -> crow::WheelMode {
        x
    }
    fn wheeldelta_(x: crow::embedder_traits::WheelDelta) -> crow::WheelDelta {
        x
    }
    fn wheelevent_(x: crow::embedder_traits::WheelEvent) -> crow::WheelEvent {
        x
    }
    fn imeevent_(x: crow::embedder_traits::ImeEvent) -> crow::ImeEvent {
        x
    }
    fn gamepadindex_(x: crow::embedder_traits::GamepadIndex) -> crow::GamepadIndex {
        x
    }
    fn gamepadinputbounds_(
        x: crow::embedder_traits::GamepadInputBounds,
    ) -> crow::GamepadInputBounds {
        x
    }
    fn gamepadsupportedhapticeffects_(
        x: crow::embedder_traits::GamepadSupportedHapticEffects,
    ) -> crow::GamepadSupportedHapticEffects {
        x
    }
    fn gamepadevent_(x: crow::embedder_traits::GamepadEvent) -> crow::GamepadEvent {
        x
    }
    fn gamepadupdatetype_(x: crow::embedder_traits::GamepadUpdateType) -> crow::GamepadUpdateType {
        x
    }
    fn webdriveruserprompt_(
        x: crow::embedder_traits::WebDriverUserPrompt,
    ) -> crow::WebDriverUserPrompt {
        x
    }
    fn webdriveruserpromptaction_(
        x: crow::embedder_traits::WebDriverUserPromptAction,
    ) -> crow::WebDriverUserPromptAction {
        x
    }
    fn customhandlersautomationmode_(
        x: crow::embedder_traits::CustomHandlersAutomationMode,
    ) -> crow::CustomHandlersAutomationMode {
        x
    }
    fn newwindowtypehint_(x: crow::embedder_traits::NewWindowTypeHint) -> crow::NewWindowTypeHint {
        x
    }
    fn webdrivercommandmsg_(
        x: crow::embedder_traits::WebDriverCommandMsg,
    ) -> crow::WebDriverCommandMsg {
        x
    }
    fn webdriverscriptcommand_(
        x: crow::embedder_traits::WebDriverScriptCommand,
    ) -> crow::WebDriverScriptCommand {
        x
    }
    fn webdriverjsresult_(x: crow::embedder_traits::WebDriverJSResult) -> crow::WebDriverJSResult {
        x
    }
    fn webdriverframeid_(x: crow::embedder_traits::WebDriverFrameId) -> crow::WebDriverFrameId {
        x
    }
    fn webdriverloadstatus_(
        x: crow::embedder_traits::WebDriverLoadStatus,
    ) -> crow::WebDriverLoadStatus {
        x
    }
    fn webdriverloadstatusmessage_(
        x: crow::embedder_traits::WebDriverLoadStatusMessage,
    ) -> crow::WebDriverLoadStatusMessage {
        x
    }
    fn webdriversenders_(x: crow::embedder_traits::WebDriverSenders) -> crow::WebDriverSenders {
        x
    }
}

/// Names that `pub use embedder_traits::*` brought to the crow root. A module
/// of crow with one of these names would hide it without an error, because an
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
        "crow modules hide names embedders use: {hidden:?}"
    );
}
