#[allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]
pub mod root {
    #[allow(unused_imports)]
    use self::super::root;
    pub use crate::sys::glue::EncodedStringCallback;
    pub(crate) use crate::sys::jsapi::*;
    pub type WantToMeasure = ::std::option::Option<
        unsafe extern "C" fn(obj: *mut root::JSObject) -> bool,
    >;
    pub type GetSize = ::std::option::Option<
        unsafe extern "C" fn(obj: *mut root::JSObject) -> usize,
    >;
    pub type StringCallback = ::std::option::Option<
        unsafe extern "C" fn(
            ptr: *const ::std::os::raw::c_char,
            len: usize,
            target: *mut ::std::os::raw::c_void,
        ),
    >;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JobQueueTraps {
        pub getHostDefinedData: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                incumbentGlobal: root::JS::MutableHandle<*mut root::JSObject>,
                optionalHostDefinedData: root::JS::MutableHandle<*mut root::JSObject>,
            ) -> bool,
        >,
        pub getHostDefinedGlobal: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                data: root::JS::MutableHandle<*mut root::JSObject>,
            ) -> bool,
        >,
        pub runJobs: ::std::option::Option<
            unsafe extern "C" fn(cx: *mut root::JSContext),
        >,
        pub traceNonGCThingMicroTask: ::std::option::Option<
            unsafe extern "C" fn(
                trc: *mut root::JSTracer,
                valuePtr: *mut root::JS::Value,
            ),
        >,
    }
    #[repr(C)]
    pub struct RustJobQueue__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    pub struct RustJobQueue {
        pub vtable_: *const RustJobQueue__bindgen_vtable,
        pub mTraps: root::JobQueueTraps,
        pub draining: bool,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct ProxyTraps {
        pub enter: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                action: root::js::BaseProxyHandler_Action,
                bp: *mut bool,
            ) -> bool,
        >,
        pub getOwnPropertyDescriptor: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                desc: root::JS::MutableHandle<root::JS::PropertyDescriptor>,
                isNone: *mut bool,
            ) -> bool,
        >,
        pub defineProperty: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                desc: root::JS::Handle<root::JS::PropertyDescriptor>,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >,
        pub ownPropertyKeys: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                props: root::JS::MutableHandleIdVector,
            ) -> bool,
        >,
        pub delete_: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >,
        pub enumerate: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                props: root::JS::MutableHandleIdVector,
            ) -> bool,
        >,
        pub getPrototypeIfOrdinary: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                isOrdinary: *mut bool,
                protop: root::JS::MutableHandleObject,
            ) -> bool,
        >,
        pub getPrototype: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                protop: root::JS::MutableHandleObject,
            ) -> bool,
        >,
        pub setPrototype: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                proto: root::JS::HandleObject,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >,
        pub setImmutablePrototype: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                succeeded: *mut bool,
            ) -> bool,
        >,
        pub preventExtensions: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >,
        pub isExtensible: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                succeeded: *mut bool,
            ) -> bool,
        >,
        pub has: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                bp: *mut bool,
            ) -> bool,
        >,
        pub get: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                receiver: root::JS::HandleValue,
                id: root::JS::HandleId,
                vp: root::JS::MutableHandleValue,
            ) -> bool,
        >,
        pub set: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                v: root::JS::HandleValue,
                receiver: root::JS::HandleValue,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >,
        pub call: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                args: *const root::JS::CallArgs,
            ) -> bool,
        >,
        pub construct: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                args: *const root::JS::CallArgs,
            ) -> bool,
        >,
        pub hasOwn: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                id: root::JS::HandleId,
                bp: *mut bool,
            ) -> bool,
        >,
        pub getOwnEnumerablePropertyKeys: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                props: root::JS::MutableHandleIdVector,
            ) -> bool,
        >,
        pub nativeCall: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                test: root::JS::IsAcceptableThis,
                impl_: root::JS::NativeImpl,
                args: root::JS::CallArgs,
            ) -> bool,
        >,
        pub objectClassIs: ::std::option::Option<
            unsafe extern "C" fn(
                obj: root::JS::HandleObject,
                classValue: root::js::ESClass,
                cx: *mut root::JSContext,
            ) -> bool,
        >,
        pub className: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
            ) -> *const ::std::os::raw::c_char,
        >,
        pub fun_toString: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                isToString: bool,
            ) -> *mut root::JSString,
        >,
        pub boxedValue_unbox: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                proxy: root::JS::HandleObject,
                vp: root::JS::MutableHandleValue,
            ) -> bool,
        >,
        pub defaultValue: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                hint: root::JSType,
                vp: root::JS::MutableHandleValue,
            ) -> bool,
        >,
        pub trace: ::std::option::Option<
            unsafe extern "C" fn(trc: *mut root::JSTracer, proxy: *mut root::JSObject),
        >,
        pub finalize: ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JS::GCContext,
                proxy: *mut root::JSObject,
            ),
        >,
        pub objectMoved: ::std::option::Option<
            unsafe extern "C" fn(
                proxy: *mut root::JSObject,
                old: *mut root::JSObject,
            ) -> usize,
        >,
        pub isCallable: ::std::option::Option<
            unsafe extern "C" fn(obj: *mut root::JSObject) -> bool,
        >,
        pub isConstructor: ::std::option::Option<
            unsafe extern "C" fn(obj: *mut root::JSObject) -> bool,
        >,
    }
    pub type InvokeScriptPreparerHook = ::std::option::Option<
        unsafe extern "C" fn(
            global: root::JS::HandleObject,
            closure: *mut root::js::ScriptEnvironmentPreparer_Closure,
        ),
    >;
    pub unsafe fn RegisterScriptEnvironmentPreparer(
        cx: *mut root::JSContext,
        hook: root::InvokeScriptPreparerHook,
    ) {
        todo!("RegisterScriptEnvironmentPreparer")
    }
    pub unsafe fn RunScriptEnvironmentPreparerClosure(
        cx: *mut root::JSContext,
        closure: *mut root::js::ScriptEnvironmentPreparer_Closure,
    ) -> bool {
        todo!("RunScriptEnvironmentPreparerClosure")
    }
    #[repr(C)]
    pub struct WrapperProxyHandler__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    pub struct WrapperProxyHandler {
        pub vtable_: *const WrapperProxyHandler__bindgen_vtable,
        pub __bindgen_padding_0: [u64; 2usize],
        pub mTraps: root::ProxyTraps,
    }
    #[repr(C)]
    pub struct BaseProxyHandler__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    pub struct BaseProxyHandler {
        pub vtable_: *const BaseProxyHandler__bindgen_vtable,
        pub __bindgen_padding_0: [u64; 2usize],
        pub mTraps: root::ProxyTraps,
        pub mExtra: *const ::std::os::raw::c_void,
    }
    #[repr(C)]
    pub struct ForwardingProxyHandler__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    pub struct ForwardingProxyHandler {
        pub vtable_: *const ForwardingProxyHandler__bindgen_vtable,
        pub __bindgen_padding_0: [u64; 2usize],
        pub mTraps: root::ProxyTraps,
        pub mExtra: *const ::std::os::raw::c_void,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSPrincipalsCallbacks {
        pub write: ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSPrincipals,
                cx: *mut root::JSContext,
                writer: *mut root::JSStructuredCloneWriter,
            ) -> bool,
        >,
        pub isSystemPrincipal: ::std::option::Option<
            unsafe extern "C" fn(arg1: *mut root::JSPrincipals) -> bool,
        >,
        pub isAddonPrincipal: ::std::option::Option<
            unsafe extern "C" fn(arg1: *mut root::JSPrincipals) -> bool,
        >,
    }
    pub unsafe fn CreateRustJSPrincipals(
        callbacks: *const root::JSPrincipalsCallbacks,
        privateData: *mut ::std::os::raw::c_void,
    ) -> *mut root::JSPrincipals {
        todo!("CreateRustJSPrincipals")
    }
    pub unsafe fn DestroyRustJSPrincipals(principals: *mut root::JSPrincipals) {
        todo!("DestroyRustJSPrincipals")
    }
    pub unsafe fn GetRustJSPrincipalsPrivate(
        principals: *mut root::JSPrincipals,
    ) -> *mut ::std::os::raw::c_void {
        todo!("GetRustJSPrincipalsPrivate")
    }
    pub unsafe fn RUST_FUNCTION_VALUE_TO_JITINFO(
        v: root::JS::Value,
    ) -> *const root::JSJitInfo {
        todo!("RUST_FUNCTION_VALUE_TO_JITINFO")
    }
    pub unsafe fn CallJitGetterOp(
        info: *const root::JSJitInfo,
        cx: *mut root::JSContext,
        thisObj: root::JS::HandleObject,
        specializedThis: *mut ::std::os::raw::c_void,
        argc: ::std::os::raw::c_uint,
        vp: *mut root::JS::Value,
    ) -> bool {
        todo!("CallJitGetterOp")
    }
    pub unsafe fn CallJitSetterOp(
        info: *const root::JSJitInfo,
        cx: *mut root::JSContext,
        thisObj: root::JS::HandleObject,
        specializedThis: *mut ::std::os::raw::c_void,
        argc: ::std::os::raw::c_uint,
        vp: *mut root::JS::Value,
    ) -> bool {
        todo!("CallJitSetterOp")
    }
    pub unsafe fn CallJitMethodOp(
        info: *const root::JSJitInfo,
        cx: *mut root::JSContext,
        thisObj: root::JS::HandleObject,
        specializedThis: *mut ::std::os::raw::c_void,
        argc: u32,
        vp: *mut root::JS::Value,
    ) -> bool {
        todo!("CallJitMethodOp")
    }
    pub unsafe fn CreateProxyHandler(
        aTraps: *const root::ProxyTraps,
        aExtra: *const ::std::os::raw::c_void,
    ) -> *const ::std::os::raw::c_void {
        todo!("CreateProxyHandler")
    }
    pub unsafe fn CreateForwardingProxyHandler(
        aTraps: *const root::ProxyTraps,
        aExtra: *const ::std::os::raw::c_void,
    ) -> *const ::std::os::raw::c_void {
        todo!("CreateForwardingProxyHandler")
    }
    pub unsafe fn CreateWrapperProxyHandler(
        aTraps: *const root::ProxyTraps,
    ) -> *const ::std::os::raw::c_void {
        todo!("CreateWrapperProxyHandler")
    }
    pub unsafe fn DeleteWrapperProxyHandler(handler: *const ::std::os::raw::c_void) {
        todo!("DeleteWrapperProxyHandler")
    }
    pub unsafe fn DeleteCompileOptions(aOpts: *mut root::JS::ReadOnlyCompileOptions) {
        todo!("DeleteCompileOptions")
    }
    pub unsafe fn NewCompileOptions(
        aCx: *mut root::JSContext,
        aFile: *const ::std::os::raw::c_char,
        aLine: ::std::os::raw::c_uint,
    ) -> *mut root::JS::ReadOnlyCompileOptions {
        todo!("NewCompileOptions")
    }
    pub unsafe fn OwningCompileOptions_for_fc(
        fc: *mut root::JS::FrontendContext,
        rhs: *const root::JS::ReadOnlyCompileOptions,
    ) -> *mut root::JS::OwningCompileOptions {
        todo!("OwningCompileOptions_for_fc")
    }
    pub unsafe fn CompileGlobalScriptToStencil_C(
        fc: *mut root::JS::FrontendContext,
        options: *const root::JS::ReadOnlyCompileOptions,
        srcBuf: *mut root::JS::SourceText<root::mozilla::Utf8Unit>,
        out_stencil: *mut root::already_AddRefed<root::JS::Stencil>,
    ) {
        todo!("CompileGlobalScriptToStencil_C")
    }
    pub unsafe fn NewProxyObject(
        aCx: *mut root::JSContext,
        aHandler: *const ::std::os::raw::c_void,
        aPriv: root::JS::HandleValue,
        proto: *mut root::JSObject,
        aClass: *const root::JSClass,
        aLazyProto: bool,
    ) -> *mut root::JSObject {
        todo!("NewProxyObject")
    }
    pub unsafe fn GetWindowProxyClass() -> *const root::JSClass {
        todo!("GetWindowProxyClass")
    }
    pub unsafe fn NewWindowProxy(
        aCx: *mut root::JSContext,
        aObj: root::JS::HandleObject,
        aHandler: *const ::std::os::raw::c_void,
    ) -> *mut root::JSObject {
        todo!("NewWindowProxy")
    }
    pub unsafe fn GetProxyReservedSlot(
        obj: *mut root::JSObject,
        slot: u32,
        dest: *mut root::JS::Value,
    ) {
        todo!("GetProxyReservedSlot")
    }
    pub unsafe fn GetProxyPrivate(obj: *mut root::JSObject, dest: *mut root::JS::Value) {
        todo!("GetProxyPrivate")
    }
    pub unsafe fn SetProxyReservedSlot(
        obj: *mut root::JSObject,
        slot: u32,
        val: *const root::JS::Value,
    ) {
        todo!("SetProxyReservedSlot")
    }
    pub unsafe fn SetProxyPrivate(
        obj: *mut root::JSObject,
        expando: *const root::JS::Value,
    ) {
        todo!("SetProxyPrivate")
    }
    pub unsafe fn int_to_jsid(i: i32, id: root::JS::MutableHandleId) {
        todo!("int_to_jsid")
    }
    pub unsafe fn RUST_JSID_TO_STRING(id: root::JS::HandleId) -> *mut root::JSString {
        todo!("RUST_JSID_TO_STRING")
    }
    pub unsafe fn RUST_SYMBOL_TO_JSID(
        sym: *mut root::JS::Symbol,
        id: root::JS::MutableHandleId,
    ) {
        todo!("RUST_SYMBOL_TO_JSID")
    }
    pub unsafe fn RUST_JSID_IS_VOID(id: root::JS::HandleId) -> bool {
        todo!("RUST_JSID_IS_VOID")
    }
    pub unsafe fn SetBuildId(
        buildId: *mut root::JS::BuildIdCharVector,
        chars: *const ::std::os::raw::c_char,
        len: usize,
    ) -> bool {
        todo!("SetBuildId")
    }
    pub unsafe fn RUST_INTERNED_STRING_TO_JSID(
        cx: *mut root::JSContext,
        str_: *mut root::JSString,
        id: root::JS::MutableHandleId,
    ) {
        todo!("RUST_INTERNED_STRING_TO_JSID")
    }
    pub unsafe fn RUST_js_GetErrorMessage(
        userRef: *mut ::std::os::raw::c_void,
        errorNumber: u32,
    ) -> *const root::JSErrorFormatString {
        todo!("RUST_js_GetErrorMessage")
    }
    pub unsafe fn IsProxyHandlerFamily(obj: *mut root::JSObject) -> bool {
        todo!("IsProxyHandlerFamily")
    }
    pub unsafe fn GetProxyHandlerFamily() -> *const ::std::os::raw::c_void {
        todo!("GetProxyHandlerFamily")
    }
    pub unsafe fn GetProxyHandlerExtra(
        obj: *mut root::JSObject,
    ) -> *const ::std::os::raw::c_void {
        todo!("GetProxyHandlerExtra")
    }
    pub unsafe fn IsWrapper(obj: *mut root::JSObject) -> bool {
        todo!("IsWrapper")
    }
    pub unsafe fn UnwrapObjectStatic(obj: *mut root::JSObject) -> *mut root::JSObject {
        todo!("UnwrapObjectStatic")
    }
    pub unsafe fn UnwrapObjectDynamic(
        obj: *mut root::JSObject,
        cx: *mut root::JSContext,
        stopAtWindowProxy: bool,
    ) -> *mut root::JSObject {
        todo!("UnwrapObjectDynamic")
    }
    pub unsafe fn UncheckedUnwrapObject(
        obj: *mut root::JSObject,
        stopAtWindowProxy: bool,
    ) -> *mut root::JSObject {
        todo!("UncheckedUnwrapObject")
    }
    pub unsafe fn CreateRootedIdVector(
        cx: *mut root::JSContext,
    ) -> *mut root::JS::PersistentRootedIdVector {
        todo!("CreateRootedIdVector")
    }
    pub unsafe fn GetIdVectorAddress(
        v: *mut root::JS::PersistentRootedIdVector,
    ) -> *mut ::std::os::raw::c_void {
        todo!("GetIdVectorAddress")
    }
    pub unsafe fn SliceRootedIdVector(
        v: *const root::JS::PersistentRootedIdVector,
        length: *mut usize,
    ) -> *const root::jsid {
        todo!("SliceRootedIdVector")
    }
    pub unsafe fn AppendToIdVector(
        v: root::JS::MutableHandleIdVector,
        id: root::JS::HandleId,
    ) -> bool {
        todo!("AppendToIdVector")
    }
    pub unsafe fn DestroyRootedIdVector(v: *mut root::JS::PersistentRootedIdVector) {
        todo!("DestroyRootedIdVector")
    }
    pub unsafe fn CreateRootedObjectVector(
        aCx: *mut root::JSContext,
    ) -> *mut root::JS::PersistentRootedObjectVector {
        todo!("CreateRootedObjectVector")
    }
    pub unsafe fn GetObjectVectorAddress(
        v: *mut root::JS::PersistentRootedObjectVector,
    ) -> *mut ::std::os::raw::c_void {
        todo!("GetObjectVectorAddress")
    }
    pub unsafe fn AppendToRootedObjectVector(
        v: *mut root::JS::PersistentRootedObjectVector,
        obj: *mut root::JSObject,
    ) -> bool {
        todo!("AppendToRootedObjectVector")
    }
    pub unsafe fn DeleteRootedObjectVector(
        v: *mut root::JS::PersistentRootedObjectVector,
    ) {
        todo!("DeleteRootedObjectVector")
    }
    pub unsafe fn CollectServoSizes(
        cx: *mut root::JSContext,
        sizes: *mut root::JS::ServoSizes,
        gs: root::GetSize,
    ) -> bool {
        todo!("CollectServoSizes")
    }
    pub unsafe fn InitializeMemoryReporter(wtm: root::WantToMeasure) {
        todo!("InitializeMemoryReporter")
    }
    pub unsafe fn CallValueTracer(
        trc: *mut root::JSTracer,
        valuep: *mut root::JS::Heap<root::JS::Value>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallValueTracer")
    }
    pub unsafe fn CallIdTracer(
        trc: *mut root::JSTracer,
        idp: *mut root::JS::Heap<root::jsid>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallIdTracer")
    }
    pub unsafe fn CallObjectTracer(
        trc: *mut root::JSTracer,
        objp: *mut root::JS::Heap<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallObjectTracer")
    }
    pub unsafe fn CallStringTracer(
        trc: *mut root::JSTracer,
        strp: *mut root::JS::Heap<*mut root::JSString>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallStringTracer")
    }
    pub unsafe fn CallSymbolTracer(
        trc: *mut root::JSTracer,
        bip: *mut root::JS::Heap<*mut root::JS::Symbol>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallSymbolTracer")
    }
    pub unsafe fn CallBigIntTracer(
        trc: *mut root::JSTracer,
        bip: *mut root::JS::Heap<*mut root::JS::BigInt>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallBigIntTracer")
    }
    pub unsafe fn CallScriptTracer(
        trc: *mut root::JSTracer,
        scriptp: *mut root::JS::Heap<*mut root::JSScript>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallScriptTracer")
    }
    pub unsafe fn CallFunctionTracer(
        trc: *mut root::JSTracer,
        funp: *mut root::JS::Heap<*mut root::JSFunction>,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallFunctionTracer")
    }
    pub unsafe fn CallObjectRootTracer(
        trc: *mut root::JSTracer,
        objp: *mut *mut root::JSObject,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallObjectRootTracer")
    }
    pub unsafe fn CallValueRootTracer(
        trc: *mut root::JSTracer,
        valp: *mut root::JS::Value,
        name: *const ::std::os::raw::c_char,
    ) {
        todo!("CallValueRootTracer")
    }
    pub unsafe fn CallPropertyDescriptorTracer(
        trc: *mut root::JSTracer,
        desc: *mut root::JS::PropertyDescriptor,
    ) {
        todo!("CallPropertyDescriptorTracer")
    }
    pub unsafe fn GetInt8ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut i8,
    ) {
        todo!("GetInt8ArrayLengthAndData")
    }
    pub unsafe fn GetUint8ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut u8,
    ) {
        todo!("GetUint8ArrayLengthAndData")
    }
    pub unsafe fn GetUint8ClampedArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut u8,
    ) {
        todo!("GetUint8ClampedArrayLengthAndData")
    }
    pub unsafe fn GetInt16ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut i16,
    ) {
        todo!("GetInt16ArrayLengthAndData")
    }
    pub unsafe fn GetUint16ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut u16,
    ) {
        todo!("GetUint16ArrayLengthAndData")
    }
    pub unsafe fn GetInt32ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut i32,
    ) {
        todo!("GetInt32ArrayLengthAndData")
    }
    pub unsafe fn GetUint32ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut u32,
    ) {
        todo!("GetUint32ArrayLengthAndData")
    }
    pub unsafe fn GetFloat32ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut f32,
    ) {
        todo!("GetFloat32ArrayLengthAndData")
    }
    pub unsafe fn GetFloat64ArrayLengthAndData(
        obj: *mut root::JSObject,
        length: *mut usize,
        isSharedMemory: *mut bool,
        data: *mut *mut f64,
    ) {
        todo!("GetFloat64ArrayLengthAndData")
    }
    pub unsafe fn NewJSAutoStructuredCloneBuffer(
        scope: root::JS::StructuredCloneScope,
        callbacks: *const root::JSStructuredCloneCallbacks,
    ) -> *mut root::JSAutoStructuredCloneBuffer {
        todo!("NewJSAutoStructuredCloneBuffer")
    }
    pub unsafe fn DeleteJSAutoStructuredCloneBuffer(
        buf: *mut root::JSAutoStructuredCloneBuffer,
    ) {
        todo!("DeleteJSAutoStructuredCloneBuffer")
    }
    pub unsafe fn GetLengthOfJSStructuredCloneData(
        data: *mut root::JSStructuredCloneData,
    ) -> usize {
        todo!("GetLengthOfJSStructuredCloneData")
    }
    pub unsafe fn CopyJSStructuredCloneData(
        src: *mut root::JSStructuredCloneData,
        dest: *mut u8,
    ) {
        todo!("CopyJSStructuredCloneData")
    }
    pub unsafe fn WriteBytesToJSStructuredCloneData(
        src: *const u8,
        len: usize,
        dest: *mut root::JSStructuredCloneData,
    ) -> bool {
        todo!("WriteBytesToJSStructuredCloneData")
    }
    pub unsafe fn JS_DequeueNextMicroTask(
        cx: *mut root::JSContext,
        task: root::JS::MutableHandle<root::JS::GenericMicroTask>,
    ) {
        todo!("JS_DequeueNextMicroTask")
    }
    pub unsafe fn JS_GetPromiseResult(
        promise: root::JS::HandleObject,
        dest: root::JS::MutableHandleValue,
    ) {
        todo!("JS_GetPromiseResult")
    }
    pub unsafe fn JS_GetScriptPrivate(
        script: *mut root::JSScript,
        dest: root::JS::MutableHandleValue,
    ) {
        todo!("JS_GetScriptPrivate")
    }
    pub unsafe fn JS_GetModulePrivate(
        module: *mut root::JSObject,
        dest: root::JS::MutableHandleValue,
    ) {
        todo!("JS_GetModulePrivate")
    }
    pub unsafe fn JS_GetScriptedCallerPrivate(
        cx: *mut root::JSContext,
        dest: root::JS::MutableHandleValue,
    ) {
        todo!("JS_GetScriptedCallerPrivate")
    }
    pub unsafe fn JS_GetReservedSlot(
        obj: *mut root::JSObject,
        index: u32,
        dest: *mut root::JS::Value,
    ) {
        todo!("JS_GetReservedSlot")
    }
    pub unsafe fn CreateJobQueue(
        aTraps: *const root::JobQueueTraps,
    ) -> *mut root::RustJobQueue {
        todo!("CreateJobQueue")
    }
    pub unsafe fn DeleteJobQueue(queue: *mut root::RustJobQueue) {
        todo!("DeleteJobQueue")
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct DispatchablePointer {
        pub ptr: u64,
    }
    pub type RustDispatchToEventLoopCallback = ::std::option::Option<
        unsafe extern "C" fn(
            closure: *mut ::std::os::raw::c_void,
            ptr: *mut root::DispatchablePointer,
        ) -> bool,
    >;
    pub unsafe fn SetUpEventLoopDispatch(
        cx: *mut root::JSContext,
        callback: root::RustDispatchToEventLoopCallback,
        startedCallback: root::JS::AsyncTaskStartedCallback,
        finishedCallback: root::JS::AsyncTaskFinishedCallback,
        closure: *mut ::std::os::raw::c_void,
    ) {
        todo!("SetUpEventLoopDispatch")
    }
    pub unsafe fn DispatchableRun(
        cx: *mut root::JSContext,
        ptr: *mut root::DispatchablePointer,
        mb: root::JS::Dispatchable_MaybeShuttingDown,
    ) {
        todo!("DispatchableRun")
    }
    pub unsafe fn StreamConsumerConsumeChunk(
        sc: *mut root::JS::StreamConsumer,
        begin: *const u8,
        length: usize,
    ) -> bool {
        todo!("StreamConsumerConsumeChunk")
    }
    pub unsafe fn StreamConsumerStreamEnd(sc: *mut root::JS::StreamConsumer) {
        todo!("StreamConsumerStreamEnd")
    }
    pub unsafe fn StreamConsumerStreamError(
        sc: *mut root::JS::StreamConsumer,
        errorCode: usize,
    ) {
        todo!("StreamConsumerStreamError")
    }
    pub unsafe fn StreamConsumerNoteResponseURLs(
        sc: *mut root::JS::StreamConsumer,
        maybeUrl: *const ::std::os::raw::c_char,
        maybeSourceMapUrl: *const ::std::os::raw::c_char,
    ) {
        todo!("StreamConsumerNoteResponseURLs")
    }
    pub unsafe fn DescribeScriptedCaller(
        cx: *mut root::JSContext,
        callback: root::StringCallback,
        message_target: *mut ::std::os::raw::c_void,
        line: *mut u32,
        col: *mut u32,
    ) -> bool {
        todo!("DescribeScriptedCaller")
    }
    pub unsafe fn PendingExceptionStackInfo(
        cx: *mut root::JSContext,
        callback: root::StringCallback,
        message_target: *mut ::std::os::raw::c_void,
        filename_target: *mut ::std::os::raw::c_void,
        line: *mut u32,
        col: *mut u32,
        dest: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("PendingExceptionStackInfo")
    }
    pub unsafe fn SetDataPropertyDescriptor(
        desc: root::JS::MutableHandle<root::JS::PropertyDescriptor>,
        value: root::JS::HandleValue,
        attrs: u32,
    ) {
        todo!("SetDataPropertyDescriptor")
    }
    pub unsafe fn DumpJSStack(
        cx: *mut root::JSContext,
        showArgs: bool,
        showLocals: bool,
        showThisProps: bool,
    ) {
        todo!("DumpJSStack")
    }
    pub unsafe fn StackGCVectorValueLength(
        vec: root::JS::Handle<
            root::JS::StackGCVector<root::JS::Value, root::js::TempAllocPolicy>,
        >,
    ) -> u32 {
        todo!("StackGCVectorValueLength")
    }
    pub unsafe fn StackGCVectorStringLength(
        vec: root::JS::Handle<
            root::JS::StackGCVector<*mut root::JSString, root::js::TempAllocPolicy>,
        >,
    ) -> u32 {
        todo!("StackGCVectorStringLength")
    }
    pub unsafe fn StackGCVectorValueAtIndex(
        vec: root::JS::Handle<
            root::JS::StackGCVector<root::JS::Value, root::js::TempAllocPolicy>,
        >,
        index: u32,
    ) -> *const root::JS::Value {
        todo!("StackGCVectorValueAtIndex")
    }
    pub unsafe fn StackGCVectorStringAtIndex(
        vec: root::JS::Handle<
            root::JS::StackGCVector<*mut root::JSString, root::js::TempAllocPolicy>,
        >,
        index: u32,
    ) -> *const *mut root::JSString {
        todo!("StackGCVectorStringAtIndex")
    }
}
