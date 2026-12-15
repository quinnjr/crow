unsafe impl Sync for root::JSClass {}
unsafe impl Sync for root::JSFunctionSpec {}
unsafe impl Sync for root::JSNativeWrapper {}
unsafe impl Sync for root::JSPropertySpec {}
unsafe impl Sync for root::JSTypedMethodJitInfo {}
#[allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]
pub mod root {
    #[repr(C)]
    #[derive(Copy, Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
    pub struct __BindgenBitfieldUnit<Storage> {
        storage: Storage,
    }
    impl<Storage> __BindgenBitfieldUnit<Storage> {
        #[inline]
        pub const fn new(storage: Storage) -> Self {
            Self { storage }
        }
    }
    impl<Storage> __BindgenBitfieldUnit<Storage>
    where
        Storage: AsRef<[u8]> + AsMut<[u8]>,
    {
        #[inline]
        fn extract_bit(byte: u8, index: usize) -> bool {
            let bit_index = if cfg!(target_endian = "big") {
                7 - (index % 8)
            } else {
                index % 8
            };
            let mask = 1 << bit_index;
            byte & mask == mask
        }
        #[inline]
        pub fn get_bit(&self, index: usize) -> bool {
            debug_assert!(index / 8 < self.storage.as_ref().len());
            let byte_index = index / 8;
            let byte = self.storage.as_ref()[byte_index];
            Self::extract_bit(byte, index)
        }
        #[inline]
        fn change_bit(byte: u8, index: usize, val: bool) -> u8 {
            let bit_index = if cfg!(target_endian = "big") {
                7 - (index % 8)
            } else {
                index % 8
            };
            let mask = 1 << bit_index;
            if val { byte | mask } else { byte & !mask }
        }
        #[inline]
        pub fn set_bit(&mut self, index: usize, val: bool) {
            debug_assert!(index / 8 < self.storage.as_ref().len());
            let byte_index = index / 8;
            let byte = &mut self.storage.as_mut()[byte_index];
            *byte = Self::change_bit(*byte, index, val);
        }
        #[inline]
        pub fn get(&self, bit_offset: usize, bit_width: u8) -> u64 {
            debug_assert!(bit_width <= 64);
            debug_assert!(bit_offset / 8 < self.storage.as_ref().len());
            debug_assert!(
                (bit_offset + (bit_width as usize)) / 8 <= self.storage.as_ref().len()
            );
            let mut val = 0;
            for i in 0..(bit_width as usize) {
                if self.get_bit(i + bit_offset) {
                    let index = if cfg!(target_endian = "big") {
                        bit_width as usize - 1 - i
                    } else {
                        i
                    };
                    val |= 1 << index;
                }
            }
            val
        }
        #[inline]
        pub fn set(&mut self, bit_offset: usize, bit_width: u8, val: u64) {
            debug_assert!(bit_width <= 64);
            debug_assert!(bit_offset / 8 < self.storage.as_ref().len());
            debug_assert!(
                (bit_offset + (bit_width as usize)) / 8 <= self.storage.as_ref().len()
            );
            for i in 0..(bit_width as usize) {
                let mask = 1 << i;
                let val_bit_is_set = val & mask == mask;
                let index = if cfg!(target_endian = "big") {
                    bit_width as usize - 1 - i
                } else {
                    i
                };
                self.set_bit(index + bit_offset, val_bit_is_set);
            }
        }
    }
    #[derive(PartialEq, Copy, Clone, Debug, Hash)]
    #[repr(C)]
    pub struct __BindgenOpaqueArray<T: Copy, const N: usize>(pub [T; N]);
    impl<T: Copy + Default, const N: usize> Default for __BindgenOpaqueArray<T, N> {
        fn default() -> Self {
            Self([<T as Default>::default(); N])
        }
    }
    #[allow(unused_imports)]
    use self::super::root;
    pub type FILE = ::libc::FILE;
    pub const JS_STRUCTURED_CLONE_VERSION: u32 = 8;
    pub const JSITER_OWNONLY: u32 = 8;
    pub const JSITER_HIDDEN: u32 = 16;
    pub const JSITER_SYMBOLS: u32 = 32;
    pub mod std {
        #[allow(unused_imports)]
        use self::super::super::root;
        pub type false_type = u8;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct tuple {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct allocator {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct vector {
            pub _address: u8,
        }
        pub type string = root::__BindgenOpaqueArray<u64, 4usize>;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct atomic {
            pub _address: u8,
        }
    }
    pub mod mozilla {
        #[allow(unused_imports)]
        use self::super::super::root;
        pub mod detail {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct SelectResultImpl {
                pub _address: u8,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct PointerType {
                pub _address: u8,
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Nothing {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Maybe {
            pub _address: u8,
        }
        pub type TimeStampValue = u64;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct BaseTimeDuration {
            pub mValue: i64,
        }
        pub type TimeDuration = root::mozilla::BaseTimeDuration;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TimeStamp {
            pub mValue: root::mozilla::TimeStampValue,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Ok {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Result {
            pub mImpl: root::mozilla::Result_Impl,
        }
        pub type Result_Impl = root::mozilla::detail::SelectResultImpl;
        pub type MallocSizeOf = ::std::option::Option<
            unsafe extern "C" fn(p: *const ::std::os::raw::c_void) -> usize,
        >;
        pub mod span_details {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct is_span_oracle {
                pub _base: root::std::false_type,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct is_span {
                pub _base: root::mozilla::span_details::is_span_oracle,
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Opaque<T> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
            pub mValue: T,
        }
        pub type Generation = root::mozilla::Opaque<u64>;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct HashMap {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct HashSet {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct DefaultHasher {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct RefCounted {
            pub _address: u8,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct RangedPtr<T> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
            pub mPtr: *mut T,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Range<T> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
            pub mStart: root::mozilla::RangedPtr<T>,
            pub mEnd: root::mozilla::RangedPtr<T>,
        }
        #[repr(C)]
        #[derive(Copy, Clone)]
        pub union Utf8Unit {
            pub mValue: ::std::os::raw::c_char,
        }
    }
    pub mod js {
        #[allow(unused_imports)]
        use self::super::super::root;
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct BaseScript {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct BaseShape {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct GetterSetter {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct PropMap {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct RegExpShared {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Shape {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Scope {
            _unused: [u8; 0],
        }
        pub mod jit {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct JitCode {
                _unused: [u8; 0],
            }
            #[repr(u16)]
            #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
            pub enum InlinableNative {
                __bindgen_cannot_repr_c_on_empty_enum = 0,
            }
            #[repr(u16)]
            #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
            pub enum TrampolineNative {
                __bindgen_cannot_repr_c_on_empty_enum = 0,
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct FrontendContext {
            _unused: [u8; 0],
        }
        pub mod gc {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct Cell {
                _unused: [u8; 0],
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TempAllocPolicy {
            pub context_bits_: usize,
        }
        pub type DefaultHasher = root::mozilla::DefaultHasher;
        pub type HashSet = u8;
        pub type HashMap = u8;
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct SavedFrame {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct GeckoProfilerThread {
            pub profilingStack_: *mut root::ProfilingStack,
            pub profilingStackIfEnabled_: *mut root::ProfilingStack,
        }
        pub mod detail {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            pub unsafe fn IsWindowSlow(obj: *mut root::JSObject) -> bool {
                todo!("IsWindowSlow")
            }
            pub unsafe fn ToWindowProxyIfWindowSlow(
                obj: *mut root::JSObject,
            ) -> *mut root::JSObject {
                todo!("ToWindowProxyIfWindowSlow")
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Nursery {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct StackRootedBase {
            pub stack: *mut *mut root::js::StackRootedBase,
            pub prev: *mut root::js::StackRootedBase,
        }
        pub unsafe fn TraceValueArray(
            trc: *mut root::JSTracer,
            length: usize,
            elements: *mut root::JS::Value,
        ) {
            todo!("TraceValueArray")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct PropertyResult {
            _unused: [u8; 0],
        }
        pub type LookupPropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                objp: root::JS::MutableHandleObject,
                propp: *mut root::js::PropertyResult,
            ) -> bool,
        >;
        pub type DefinePropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                desc: root::JS::Handle<root::JS::PropertyDescriptor>,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >;
        pub type HasPropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                foundp: *mut bool,
            ) -> bool,
        >;
        pub type GetPropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                receiver: root::JS::HandleValue,
                id: root::JS::HandleId,
                vp: root::JS::MutableHandleValue,
            ) -> bool,
        >;
        pub type SetPropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                v: root::JS::HandleValue,
                receiver: root::JS::HandleValue,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >;
        pub type GetOwnPropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                desc: u64,
            ) -> bool,
        >;
        pub type DeletePropertyOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                id: root::JS::HandleId,
                result: *mut root::JS::ObjectOpResult,
            ) -> bool,
        >;
        #[repr(C)]
        pub struct ElementAdder {
            pub resObj_: root::JS::RootedObject,
            pub vp_: *mut root::JS::Value,
            pub index_: u32,
            pub getBehavior_: root::js::ElementAdder_GetBehavior,
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ElementAdder_GetBehavior {
            CheckHasElemPreserveHoles = 0,
            GetElement = 1,
        }
        pub type GetElementsOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                obj: root::JS::HandleObject,
                begin: u32,
                end: u32,
                adder: *mut root::js::ElementAdder,
            ) -> bool,
        >;
        pub type ClassObjectCreationOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                key: root::JSProtoKey,
            ) -> *mut root::JSObject,
        >;
        pub type FinishClassInitOp = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                ctor: root::JS::HandleObject,
                proto: root::JS::HandleObject,
            ) -> bool,
        >;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ClassSpec {
            pub createConstructor: root::js::ClassObjectCreationOp,
            pub createPrototype: root::js::ClassObjectCreationOp,
            pub constructorFunctions: *const root::JSFunctionSpec,
            pub constructorProperties: *const root::JSPropertySpec,
            pub prototypeFunctions: *const root::JSFunctionSpec,
            pub prototypeProperties: *const root::JSPropertySpec,
            pub finishInit: root::js::FinishClassInitOp,
            pub flags: usize,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ClassExtension {
            pub objectMovedOp: root::JSObjectMovedOp,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ObjectOps {
            pub lookupProperty: root::js::LookupPropertyOp,
            pub defineProperty: root::js::DefinePropertyOp,
            pub hasProperty: root::js::HasPropertyOp,
            pub getProperty: root::js::GetPropertyOp,
            pub setProperty: root::js::SetPropertyOp,
            pub getOwnPropertyDescriptor: root::js::GetOwnPropertyOp,
            pub deleteProperty: root::js::DeletePropertyOp,
            pub getElements: root::js::GetElementsOp,
            pub funToString: root::JSFunToStringOp,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ESClass {
            Object = 0,
            Array = 1,
            Number = 2,
            String = 3,
            Boolean = 4,
            RegExp = 5,
            ArrayBuffer = 6,
            SharedArrayBuffer = 7,
            Date = 8,
            Set = 9,
            Map = 10,
            Promise = 11,
            MapIterator = 12,
            SetIterator = 13,
            Arguments = 14,
            Error = 15,
            BigInt = 16,
            Function = 17,
            Other = 18,
        }
        pub mod gcstats {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct Statistics {
                _unused: [u8; 0],
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Debugger {
            _unused: [u8; 0],
        }
        pub type Vector = u8;
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct RefCounted {
            pub mRefCnt: root::MozRefCountType,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct AtomicRefCounted {
            pub mRefCnt: u64,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum StackFormat {
            SpiderMonkey = 0,
            V8 = 1,
            Default = 2,
        }
        pub mod frontend {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct InitialStencilAndDelazifications {
                _unused: [u8; 0],
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct PreallocatedCompilationGCOutput {
                _unused: [u8; 0],
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct ScriptSource {
            _unused: [u8; 0],
        }
        pub unsafe fn ToBooleanSlow(v: root::JS::HandleValue) -> bool {
            todo!("ToBooleanSlow")
        }
        pub unsafe fn ToNumberSlow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            dp: *mut f64,
        ) -> bool {
            todo!("ToNumberSlow")
        }
        pub unsafe fn ToInt32Slow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            out: *mut i32,
        ) -> bool {
            todo!("ToInt32Slow")
        }
        pub unsafe fn ToUint32Slow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            out: *mut u32,
        ) -> bool {
            todo!("ToUint32Slow")
        }
        pub unsafe fn ToUint16Slow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            out: *mut u16,
        ) -> bool {
            todo!("ToUint16Slow")
        }
        pub unsafe fn ToInt64Slow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            out: *mut i64,
        ) -> bool {
            todo!("ToInt64Slow")
        }
        pub unsafe fn ToUint64Slow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
            out: *mut u64,
        ) -> bool {
            todo!("ToUint64Slow")
        }
        pub unsafe fn ToStringSlow(
            cx: *mut root::JSContext,
            v: root::JS::HandleValue,
        ) -> *mut root::JSString {
            todo!("ToStringSlow")
        }
        #[repr(C)]
        pub struct BaseProxyHandler__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct BaseProxyHandler {
            pub vtable_: *const BaseProxyHandler__bindgen_vtable,
            pub mFamily: *const ::std::os::raw::c_void,
            pub mHasPrototype: bool,
            pub mHasSecurityPolicy: bool,
        }
        pub type BaseProxyHandler_Action = u32;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ProxyOptions {
            pub lazyProto_: bool,
            pub clasp_: *const root::JSClass,
        }
        pub unsafe fn NewProxyObject(
            cx: *mut root::JSContext,
            handler: *const root::js::BaseProxyHandler,
            priv_: root::JS::HandleValue,
            proto: *mut root::JSObject,
            options: *const root::js::ProxyOptions,
        ) -> *mut root::JSObject {
            todo!("NewProxyObject")
        }
        pub static ProxyClassOps: root::JSClassOps = unsafe { ::std::mem::zeroed() };
        pub static ProxyClassExtension: root::js::ClassExtension = unsafe {
            ::std::mem::zeroed()
        };
        pub static ProxyObjectOps: root::js::ObjectOps = unsafe { ::std::mem::zeroed() };
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct SharedArrayRawBufferRefs {
            pub refs_: root::__BindgenOpaqueArray<u64, 3usize>,
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ForwardingProxyHandler {
            pub _base: root::js::BaseProxyHandler,
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Wrapper {
            pub _base: root::js::ForwardingProxyHandler,
            pub mFlags: ::std::os::raw::c_uint,
        }
        pub unsafe fn CheckedUnwrapStatic(
            obj: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("CheckedUnwrapStatic")
        }
        pub unsafe fn UnwrapArrayBufferView(
            obj: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapArrayBufferView")
        }
        pub unsafe fn GetArrayBufferViewLengthAndData(
            obj: *mut root::JSObject,
            length: *mut usize,
            isSharedMemory: *mut bool,
            data: *mut *mut u8,
        ) {
            todo!("GetArrayBufferViewLengthAndData")
        }
        pub unsafe fn UnwrapInt8Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapInt8Array")
        }
        pub unsafe fn UnwrapUint8Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapUint8Array")
        }
        pub unsafe fn UnwrapInt16Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapInt16Array")
        }
        pub unsafe fn UnwrapUint16Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapUint16Array")
        }
        pub unsafe fn UnwrapInt32Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapInt32Array")
        }
        pub unsafe fn UnwrapUint32Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapUint32Array")
        }
        pub unsafe fn UnwrapFloat32Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapFloat32Array")
        }
        pub unsafe fn UnwrapFloat64Array(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapFloat64Array")
        }
        pub unsafe fn UnwrapUint8ClampedArray(
            maybeWrapped: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapUint8ClampedArray")
        }
        pub unsafe fn SetWindowProxyClass(
            cx: *mut root::JSContext,
            clasp: *const root::JSClass,
        ) {
            todo!("SetWindowProxyClass")
        }
        pub unsafe fn SetWindowProxy(
            cx: *mut root::JSContext,
            global: root::JS::Handle<*mut root::JSObject>,
            windowProxy: root::JS::Handle<*mut root::JSObject>,
        ) {
            todo!("SetWindowProxy")
        }
        pub unsafe fn IsWindowProxy(obj: *mut root::JSObject) -> bool {
            todo!("IsWindowProxy")
        }
        pub unsafe fn IsArgumentsObject(obj: root::JS::HandleObject) -> bool {
            todo!("IsArgumentsObject")
        }
        pub unsafe fn AddRawValueRoot(
            cx: *mut root::JSContext,
            vp: *mut root::JS::Value,
            name: *const ::std::os::raw::c_char,
        ) -> bool {
            todo!("AddRawValueRoot")
        }
        pub unsafe fn RemoveRawValueRoot(
            cx: *mut root::JSContext,
            vp: *mut root::JS::Value,
        ) {
            todo!("RemoveRawValueRoot")
        }
        pub type PreserveWrapperCallback = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSContext,
                arg2: root::JS::HandleObject,
            ) -> bool,
        >;
        pub type HasReleasedWrapperCallback = ::std::option::Option<
            unsafe extern "C" fn(arg1: root::JS::HandleObject) -> bool,
        >;
        pub unsafe fn IsSystemCompartment(comp: *mut root::JS::Compartment) -> bool {
            todo!("IsSystemCompartment")
        }
        pub unsafe fn IsSharableCompartment(comp: *mut root::JS::Compartment) -> bool {
            todo!("IsSharableCompartment")
        }
        pub unsafe fn AssertSameCompartment(
            cx: *mut root::JSContext,
            obj: *mut root::JSObject,
        ) {
            todo!("AssertSameCompartment")
        }
        pub unsafe fn DefineFunctionWithReserved(
            cx: *mut root::JSContext,
            obj: *mut root::JSObject,
            name: *const ::std::os::raw::c_char,
            call: root::JSNative,
            nargs: ::std::os::raw::c_uint,
            attrs: ::std::os::raw::c_uint,
        ) -> *mut root::JSFunction {
            todo!("DefineFunctionWithReserved")
        }
        pub unsafe fn NewFunctionWithReserved(
            cx: *mut root::JSContext,
            call: root::JSNative,
            nargs: ::std::os::raw::c_uint,
            flags: ::std::os::raw::c_uint,
            name: *const ::std::os::raw::c_char,
        ) -> *mut root::JSFunction {
            todo!("NewFunctionWithReserved")
        }
        pub unsafe fn GetFunctionNativeReserved(
            fun: *mut root::JSObject,
            which: usize,
        ) -> *const root::JS::Value {
            todo!("GetFunctionNativeReserved")
        }
        pub unsafe fn SetFunctionNativeReserved(
            fun: *mut root::JSObject,
            which: usize,
            val: *const root::JS::Value,
        ) {
            todo!("SetFunctionNativeReserved")
        }
        pub unsafe fn GetObjectProto(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            proto: root::JS::MutableHandleObject,
        ) -> bool {
            todo!("GetObjectProto")
        }
        pub unsafe fn GetStaticPrototype(
            obj: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("GetStaticPrototype")
        }
        pub unsafe fn GetPropertyKeys(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            flags: ::std::os::raw::c_uint,
            props: root::JS::MutableHandleIdVector,
        ) -> bool {
            todo!("GetPropertyKeys")
        }
        pub unsafe fn StringIsArrayIndex(
            str_: *const root::JSLinearString,
            indexp: *mut u32,
        ) -> bool {
            todo!("StringIsArrayIndex")
        }
        pub unsafe fn StringIsArrayIndex1(
            str_: *const u16,
            length: u32,
            indexp: *mut u32,
        ) -> bool {
            todo!("StringIsArrayIndex1")
        }
        pub unsafe fn SetPreserveWrapperCallbacks(
            cx: *mut root::JSContext,
            preserveWrapper: root::js::PreserveWrapperCallback,
            hasReleasedWrapper: root::js::HasReleasedWrapperCallback,
        ) {
            todo!("SetPreserveWrapperCallbacks")
        }
        pub type DOMInstanceClassHasProtoAtDepth = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *const root::JSClass,
                arg2: u32,
                arg3: u32,
            ) -> bool,
        >;
        pub type DOMInstanceClassIsError = ::std::option::Option<
            unsafe extern "C" fn(arg1: *const root::JSClass) -> bool,
        >;
        pub type DOMExtractExceptionInfo = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSContext,
                arg2: root::JS::HandleObject,
                arg3: *mut bool,
                arg4: root::JS::MutableHandle<*mut root::JSString>,
                arg5: *mut u32,
                arg6: *mut u32,
                arg7: root::JS::MutableHandle<*mut root::JSString>,
            ) -> bool,
        >;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct JSDOMCallbacks {
            pub instanceClassMatchesProto: root::js::DOMInstanceClassHasProtoAtDepth,
            pub instanceClassIsError: root::js::DOMInstanceClassIsError,
            pub extractExceptionInfo: root::js::DOMExtractExceptionInfo,
        }
        pub type DOMCallbacks = root::js::JSDOMCallbacks;
        pub unsafe fn SetDOMCallbacks(
            cx: *mut root::JSContext,
            callbacks: *const root::js::DOMCallbacks,
        ) {
            todo!("SetDOMCallbacks")
        }
        pub unsafe fn DateGetMsecSinceEpoch(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            msecSinceEpoch: *mut f64,
        ) -> bool {
            todo!("DateGetMsecSinceEpoch")
        }
        #[repr(C)]
        pub struct ScriptEnvironmentPreparer_Closure__bindgen_vtable(
            ::std::os::raw::c_void,
        );
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ScriptEnvironmentPreparer_Closure {
            pub vtable_: *const ScriptEnvironmentPreparer_Closure__bindgen_vtable,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum MemoryUse {
            __bindgen_cannot_repr_c_on_empty_enum = 0,
        }
        #[repr(C)]
        pub struct CompartmentTransplantCallback__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct CompartmentTransplantCallback {
            pub vtable_: *const CompartmentTransplantCallback__bindgen_vtable,
        }
    }
    pub mod JS {
        #[allow(unused_imports)]
        use self::super::super::root;
        pub type Heap<T> = crate::sys::jsgc::Heap<T>;
        pub type Rooted<T> = crate::sys::jsgc::Rooted<T>;
        pub type StackGCVector<T, AllocPolicy> = crate::sys::jsgc::StackGCVector<
            T,
            AllocPolicy,
        >;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Error {
            pub kind: root::JS::Error_ErrorKind,
        }
        #[repr(u64)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum Error_ErrorKind {
            Unspecified = 2,
            OOM = 4,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct OOM {
            pub _base: root::JS::Error,
        }
        pub type Result = root::mozilla::Result;
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct GCContext {
            _unused: [u8; 0],
        }
        pub type Latin1Char = ::std::os::raw::c_uchar;
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Symbol {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct BigInt {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Compartment {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Realm {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Runtime {
            _unused: [u8; 0],
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone)]
        pub struct Zone {
            _unused: [u8; 0],
        }
        pub type HandleFunction = root::JS::Handle<*mut root::JSFunction>;
        pub type HandleId = root::JS::Handle<root::JS::PropertyKey>;
        pub type HandleObject = root::JS::Handle<*mut root::JSObject>;
        pub type HandleScript = root::JS::Handle<*mut root::JSScript>;
        pub type HandleString = root::JS::Handle<*mut root::JSString>;
        pub type HandleSymbol = root::JS::Handle<*mut root::JS::Symbol>;
        pub type HandleValue = root::JS::Handle<root::JS::Value>;
        pub type MutableHandleFunction = root::JS::MutableHandle<*mut root::JSFunction>;
        pub type MutableHandleId = root::JS::MutableHandle<root::JS::PropertyKey>;
        pub type MutableHandleObject = root::JS::MutableHandle<*mut root::JSObject>;
        pub type MutableHandleScript = root::JS::MutableHandle<*mut root::JSScript>;
        pub type MutableHandleString = root::JS::MutableHandle<*mut root::JSString>;
        pub type MutableHandleSymbol = root::JS::MutableHandle<*mut root::JS::Symbol>;
        pub type MutableHandleValue = root::JS::MutableHandle<root::JS::Value>;
        pub type RootedObject = root::JS::Rooted<*mut root::JSObject>;
        pub type RootedValue = root::JS::Rooted<root::JS::Value>;
        pub type PersistentRootedIdVector = u8;
        pub type PersistentRootedObjectVector = u8;
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum TraceKind {
            Object = 0,
            BigInt = 1,
            String = 2,
            GetterSetter = 3,
            Symbol = 4,
            Shape = 5,
            Null = 6,
            BaseShape = 7,
            JitCode = 8,
            Script = 9,
            Scope = 10,
            RegExpShared = 11,
            PropMap = 12,
        }
        #[repr(i8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum RootKind {
            BaseShape = 0,
            JitCode = 1,
            Scope = 2,
            Object = 3,
            Script = 4,
            Shape = 5,
            String = 6,
            Symbol = 7,
            BigInt = 8,
            RegExpShared = 9,
            GetterSetter = 10,
            PropMap = 11,
            Id = 12,
            Value = 13,
            Traceable = 14,
            Limit = 15,
        }
        pub type UniqueChars = u64;
        pub mod detail {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct IncludeUsedRval {
                pub usedRval_: bool,
            }
        }
        pub mod shadow {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(C)]
            #[derive(Copy, Clone)]
            pub struct String {
                pub flags_: usize,
                pub __bindgen_anon_1: root::JS::shadow::String__bindgen_ty_1,
                pub externalCallbacks: *const root::JSExternalStringCallbacks,
            }
            #[repr(C)]
            #[derive(Copy, Clone)]
            pub union String__bindgen_ty_1 {
                pub nonInlineCharsLatin1: *const root::JS::Latin1Char,
                pub nonInlineCharsTwoByte: *const u16,
                pub inlineStorageLatin1: [root::JS::Latin1Char; 1usize],
                pub inlineStorageTwoByte: [u16; 1usize],
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Symbol {
                pub _1: *mut ::std::os::raw::c_void,
                pub code_: u32,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Zone {
                pub runtime_: *mut root::JSRuntime,
                pub barrierTracer_: *mut root::JSTracer,
                pub needsMarkingBarrier_: root::JS::shadow::Zone_BarrierState,
                pub gcState_: root::JS::shadow::Zone_GCState,
                pub kind_: root::JS::shadow::Zone_Kind,
            }
            #[repr(u32)]
            #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
            pub enum Zone_GCState {
                NoGC = 0,
                Prepare = 1,
                MarkBlackOnly = 2,
                MarkBlackAndGray = 3,
                Sweep = 4,
                Finished = 5,
                Compact = 6,
                VerifyPreBarriers = 7,
                Limit = 8,
            }
            pub type Zone_BarrierState = u32;
            #[repr(u8)]
            #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
            pub enum Zone_Kind {
                NormalZone = 0,
                AtomsZone = 1,
                SystemZone = 2,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Realm {
                pub compartment_: *mut root::JS::Compartment,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct BaseShape {
                pub clasp: *const root::JSClass,
                pub realm: *mut root::JS::Realm,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Shape {
                pub base: *mut root::JS::shadow::BaseShape,
                pub immutableFlags: u32,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Object {
                pub shape: *mut root::JS::shadow::Shape,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct NativeObject {
                pub _base: root::JS::shadow::Object,
                pub slots: *mut root::JS::Value,
                pub _1: *mut ::std::os::raw::c_void,
            }
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq)]
            pub struct Function {
                pub _base: root::JS::shadow::NativeObject,
            }
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum HeapState {
            Idle = 0,
            Tracing = 1,
            MajorCollecting = 2,
            MinorCollecting = 3,
            CycleCollecting = 4,
        }
        pub unsafe fn RuntimeHeapState() -> root::JS::HeapState {
            todo!("RuntimeHeapState")
        }
        pub unsafe fn GCTraceKindToAscii(
            kind: root::JS::TraceKind,
        ) -> *const ::std::os::raw::c_char {
            todo!("GCTraceKindToAscii")
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum TracerKind {
            Marking = 0,
            Tenuring = 1,
            Moving = 2,
            ClearEdges = 3,
            Sweeping = 4,
            MinorSweeping = 5,
            Barrier = 6,
            Callback = 7,
            UnmarkGray = 8,
            VerifyTraceProtoAndIface = 9,
            CompartmentCheck = 10,
            HeapCheck = 11,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum WeakMapTraceAction {
            Skip = 0,
            Expand = 1,
            TraceValues = 2,
            TraceKeysAndValues = 3,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum WeakEdgeTraceAction {
            Skip = 0,
            Trace = 1,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TraceOptions {
            pub weakMapAction: root::JS::WeakMapTraceAction,
            pub weakEdgeAction: root::JS::WeakEdgeTraceAction,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TracingContext {
            pub index_: usize,
            pub functor_: *mut root::JS::TracingContext_Functor,
        }
        #[repr(C)]
        pub struct TracingContext_Functor__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TracingContext_Functor {
            pub vtable_: *const TracingContext_Functor__bindgen_vtable,
        }
        pub type NativeStackSize = usize;
        pub type NativeStackLimit = usize;
        pub unsafe fn GetCurrentRealmOrNull(
            cx: *mut root::JSContext,
        ) -> *mut root::JS::Realm {
            todo!("GetCurrentRealmOrNull")
        }
        pub unsafe fn GetObjectRealmOrNull(
            obj: *mut root::JSObject,
        ) -> *mut root::JS::Realm {
            todo!("GetObjectRealmOrNull")
        }
        pub unsafe fn GetRealmGlobalOrNull(
            realm: *mut root::JS::Realm,
        ) -> *mut root::JSObject {
            todo!("GetRealmGlobalOrNull")
        }
        pub unsafe fn GetRealmObjectPrototype(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetRealmObjectPrototype")
        }
        pub unsafe fn GetRealmFunctionPrototype(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetRealmFunctionPrototype")
        }
        pub unsafe fn GetRealmErrorPrototype(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetRealmErrorPrototype")
        }
        pub unsafe fn GetRealmIteratorPrototype(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetRealmIteratorPrototype")
        }
        pub unsafe fn GetRealmKeyObject(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetRealmKeyObject")
        }
        pub unsafe fn GetFunctionRealm(
            cx: *mut root::JSContext,
            objArg: root::JS::HandleObject,
        ) -> *mut root::JS::Realm {
            todo!("GetFunctionRealm")
        }
        pub unsafe fn EnterRealm(
            cx: *mut root::JSContext,
            target: *mut root::JSObject,
        ) -> *mut root::JS::Realm {
            todo!("EnterRealm")
        }
        pub unsafe fn LeaveRealm(
            cx: *mut root::JSContext,
            oldRealm: *mut root::JS::Realm,
        ) {
            todo!("LeaveRealm")
        }
        pub unsafe fn HeapObjectWriteBarriers(
            objp: *mut *mut root::JSObject,
            prev: *mut root::JSObject,
            next: *mut root::JSObject,
        ) {
            todo!("HeapObjectWriteBarriers")
        }
        pub unsafe fn HeapStringWriteBarriers(
            objp: *mut *mut root::JSString,
            prev: *mut root::JSString,
            next: *mut root::JSString,
        ) {
            todo!("HeapStringWriteBarriers")
        }
        pub unsafe fn HeapBigIntWriteBarriers(
            bip: *mut *mut root::JS::BigInt,
            prev: *mut root::JS::BigInt,
            next: *mut root::JS::BigInt,
        ) {
            todo!("HeapBigIntWriteBarriers")
        }
        pub unsafe fn HeapScriptWriteBarriers(
            objp: *mut *mut root::JSScript,
            prev: *mut root::JSScript,
            next: *mut root::JSScript,
        ) {
            todo!("HeapScriptWriteBarriers")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Handle<T> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
            pub ptr: *const T,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct MutableHandle<T> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
            pub ptr: *mut T,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum AutoGCRooterKind {
            WrapperVector = 0,
            Wrapper = 1,
            Custom = 2,
            Limit = 3,
        }
        pub type RootedListHeads = root::__BindgenOpaqueArray<u64, 15usize>;
        pub type AutoRooterListHeads = root::__BindgenOpaqueArray<u64, 3usize>;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct RootingContext {
            pub stackRoots_: root::JS::RootedListHeads,
            pub autoGCRooters_: root::JS::AutoRooterListHeads,
            pub geckoProfiler_: root::js::GeckoProfilerThread,
            pub nursery_: *mut root::js::Nursery,
            pub zone_: *mut root::JS::Zone,
            pub realm_: *mut root::JS::Realm,
            pub nativeStackLimit: [root::JS::NativeStackLimit; 3usize],
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct AutoGCRooter {
            pub down: *mut root::JS::AutoGCRooter,
            pub stackTop: *mut *mut root::JS::AutoGCRooter,
            pub kind_: root::JS::AutoGCRooter_Kind,
        }
        pub use self::super::super::root::JS::AutoGCRooterKind as AutoGCRooter_Kind;
        #[repr(C)]
        pub struct CustomAutoRooter__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct CustomAutoRooter {
            pub vtable_: *const CustomAutoRooter__bindgen_vtable,
            pub _base: root::JS::AutoGCRooter,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Value {
            pub asBits_: u64,
        }
        pub unsafe fn HeapValueWriteBarriers(
            valuep: *mut root::JS::Value,
            prev: *const root::JS::Value,
            next: *const root::JS::Value,
        ) {
            todo!("HeapValueWriteBarriers")
        }
        pub use crate::sys::jsval::{NullHandleValue, TrueHandleValue, UndefinedHandleValue};
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct HandleValueArray {
            pub length_: usize,
            pub elements_: *const root::JS::Value,
        }
        pub unsafe fn IsCallable(obj: *mut root::JSObject) -> bool {
            todo!("IsCallable")
        }
        pub unsafe fn IsConstructor(obj: *mut root::JSObject) -> bool {
            todo!("IsConstructor")
        }
        pub unsafe fn Call(
            cx: *mut root::JSContext,
            thisv: root::JS::Handle<root::JS::Value>,
            fun: root::JS::Handle<root::JS::Value>,
            args: *const root::JS::HandleValueArray,
            rval: root::JS::MutableHandle<root::JS::Value>,
        ) -> bool {
            todo!("Call")
        }
        pub unsafe fn Construct(
            cx: *mut root::JSContext,
            fun: root::JS::Handle<root::JS::Value>,
            newTarget: root::JS::Handle<*mut root::JSObject>,
            args: *const root::JS::HandleValueArray,
            objp: root::JS::MutableHandle<*mut root::JSObject>,
        ) -> bool {
            todo!("Construct")
        }
        pub unsafe fn Construct1(
            cx: *mut root::JSContext,
            fun: root::JS::Handle<root::JS::Value>,
            args: *const root::JS::HandleValueArray,
            objp: root::JS::MutableHandle<*mut root::JSObject>,
        ) -> bool {
            todo!("Construct1")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct UTF8Chars {
            pub _base: root::mozilla::Range<::std::os::raw::c_uchar>,
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ConstUTF8CharsZ {
            pub data_: *const ::std::os::raw::c_char,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TwoByteChars {
            pub _base: root::mozilla::Range<u16>,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct PropertyKey {
            pub asBits_: usize,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ObjectOpResult {
            pub code_: usize,
        }
        #[repr(u64)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ObjectOpResult_SpecialCodes {
            OkCode = 0,
            Uninitialized = 18446744073709551615,
        }
        #[repr(C, packed(4))]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ColumnNumberOneOrigin {
            pub _base: u32,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TaggedColumnNumberOneOrigin {
            pub value_: u32,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct Prefs {
            pub _address: u8,
        }
        pub type FrontendContext = root::js::FrontendContext;
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum AsmJSOption {
            Enabled = 0,
            DisabledByAsmJSPref = 1,
            DisabledByLinker = 2,
            DisabledByNoWasmCompiler = 3,
            DisabledByDebugger = 4,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum DelazificationOption {
            OnDemandOnly = 0,
            CheckConcurrentWithOnDemand = 1,
            ConcurrentDepthFirst = 2,
            ConcurrentLargeFirst = 3,
            ParseEverythingEagerly = 4,
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum EagerBaselineOption {
            None = 0,
            JitHints = 1,
            Aggressive = 2,
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct PrefableCompileOptions {
            pub _bitfield_align_1: [u8; 0],
            pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 1usize]>,
            pub asmJSOption_: root::JS::AsmJSOption,
        }
        impl PrefableCompileOptions {
            #[inline]
            pub fn sourcePragmas_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
            }
            #[inline]
            pub fn explicitResourceManagement_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
            }
            #[inline]
            pub fn sourcePhaseImports_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(2usize, 1u8) as u8) }
            }
            #[inline]
            pub fn throwOnAsmJSValidationFailure_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(3usize, 1u8) as u8) }
            }
            #[inline]
            pub fn new_bitfield_1(
                sourcePragmas_: bool,
                explicitResourceManagement_: bool,
                sourcePhaseImports_: bool,
                throwOnAsmJSValidationFailure_: bool,
            ) -> root::__BindgenBitfieldUnit<[u8; 1usize]> {
                let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<
                    [u8; 1usize],
                > = Default::default();
                __bindgen_bitfield_unit
                    .set(
                        0usize,
                        1u8,
                        {
                            let sourcePragmas_: u8 = unsafe {
                                ::std::mem::transmute(sourcePragmas_)
                            };
                            sourcePragmas_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        1usize,
                        1u8,
                        {
                            let explicitResourceManagement_: u8 = unsafe {
                                ::std::mem::transmute(explicitResourceManagement_)
                            };
                            explicitResourceManagement_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        2usize,
                        1u8,
                        {
                            let sourcePhaseImports_: u8 = unsafe {
                                ::std::mem::transmute(sourcePhaseImports_)
                            };
                            sourcePhaseImports_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        3usize,
                        1u8,
                        {
                            let throwOnAsmJSValidationFailure_: u8 = unsafe {
                                ::std::mem::transmute(throwOnAsmJSValidationFailure_)
                            };
                            throwOnAsmJSValidationFailure_ as u64
                        },
                    );
                __bindgen_bitfield_unit
            }
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TransitiveCompileOptions {
            pub filename_: root::JS::ConstUTF8CharsZ,
            pub introducerFilename_: root::JS::ConstUTF8CharsZ,
            pub sourceMapURL_: *const u16,
            pub mutedErrors_: bool,
            pub forceStrictMode_: bool,
            pub alwaysUseFdlibm_: bool,
            pub skipFilenameValidation_: bool,
            pub hideScriptFromDebugger_: bool,
            pub deferDebugMetadata_: bool,
            pub eagerDelazificationStrategy_: root::JS::DelazificationOption,
            pub eagerBaselineStrategy_: root::JS::EagerBaselineOption,
            pub selfHostingMode: bool,
            pub discardSource: bool,
            pub sourceIsLazy: bool,
            pub allowHTMLComments: bool,
            pub nonSyntacticScope: bool,
            pub topLevelAwait: bool,
            pub borrowBuffer: bool,
            pub usePinnedBytecode: bool,
            pub prefableOptions_: root::JS::PrefableCompileOptions,
            pub introductionType: *const ::std::os::raw::c_char,
            pub introductionLineno: ::std::os::raw::c_uint,
            pub introductionOffset: u32,
            pub hasIntroductionInfo: bool,
        }
        #[repr(C, packed)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ReadOnlyCompileOptions {
            pub _base: root::JS::TransitiveCompileOptions,
            pub lineno: u32,
            pub column: root::JS::ColumnNumberOneOrigin,
            pub scriptSourceOffset: ::std::os::raw::c_uint,
            pub isRunOnce: bool,
            pub noScriptRval: bool,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct OwningCompileOptions {
            pub _base: root::JS::ReadOnlyCompileOptions,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct CompileOptions {
            pub _base: root::JS::ReadOnlyCompileOptions,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct InstantiateOptions {
            pub skipFilenameValidation: bool,
            pub hideScriptFromDebugger: bool,
            pub deferDebugMetadata: bool,
            pub eagerDelazificationStrategy_: root::JS::DelazificationOption,
            pub eagerBaselineStrategy_: root::JS::EagerBaselineOption,
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum GCOptions {
            Normal = 0,
            Shrink = 1,
            Shutdown = 2,
        }
        impl root::JS::GCReason {
            pub const DOM_WINDOW_UTILS: root::JS::GCReason = GCReason::FIRST_FIREFOX_REASON;
        }
        impl root::JS::GCReason {
            pub const PREPARE_FOR_PAGELOAD: root::JS::GCReason = GCReason::LAST_FIREFOX_REASON;
        }
        impl root::JS::GCReason {
            pub const RESERVED1: root::JS::GCReason = GCReason::FIRST_RESERVED_REASON;
        }
        impl root::JS::GCReason {
            pub const NUM_TELEMETRY_REASONS: root::JS::GCReason = GCReason::NUM_REASONS;
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum GCReason {
            FIRST_FIREFOX_REASON = 33,
            LAST_FIREFOX_REASON = 57,
            FIRST_RESERVED_REASON = 90,
            API = 0,
            EAGER_ALLOC_TRIGGER = 1,
            DESTROY_RUNTIME = 2,
            ROOTS_REMOVED = 3,
            LAST_DITCH = 4,
            TOO_MUCH_MALLOC = 5,
            ALLOC_TRIGGER = 6,
            DEBUG_GC = 7,
            COMPARTMENT_REVIVED = 8,
            RESET = 9,
            OUT_OF_NURSERY = 10,
            EVICT_NURSERY = 11,
            FULL_CELL_PTR_GETTER_SETTER_BUFFER = 12,
            SHARED_MEMORY_LIMIT = 13,
            EAGER_NURSERY_COLLECTION = 14,
            BG_TASK_FINISHED = 15,
            ABORT_GC = 16,
            FULL_WHOLE_CELL_BUFFER = 17,
            FULL_GENERIC_BUFFER = 18,
            FULL_VALUE_BUFFER = 19,
            FULL_CELL_PTR_OBJ_BUFFER = 20,
            FULL_SLOT_BUFFER = 21,
            FULL_SHAPE_BUFFER = 22,
            TOO_MUCH_WASM_MEMORY = 23,
            DISABLE_GENERATIONAL_GC = 24,
            FINISH_GC = 25,
            PREPARE_FOR_TRACING = 26,
            FULL_WASM_ANYREF_BUFFER = 27,
            FULL_CELL_PTR_STR_BUFFER = 28,
            TOO_MUCH_JIT_CODE = 29,
            FULL_CELL_PTR_BIGINT_BUFFER = 30,
            UNUSED4 = 31,
            NURSERY_MALLOC_BUFFERS = 32,
            COMPONENT_UTILS = 34,
            MEM_PRESSURE = 35,
            CC_FINISHED = 36,
            CC_FORCED = 37,
            LOAD_END = 38,
            UNUSED3 = 39,
            PAGE_HIDE = 40,
            NSJSCONTEXT_DESTROY = 41,
            WORKER_SHUTDOWN = 42,
            SET_DOC_SHELL = 43,
            DOM_UTILS = 44,
            DOM_IPC = 45,
            DOM_WORKER = 46,
            INTER_SLICE_GC = 47,
            UNUSED1 = 48,
            FULL_GC_TIMER = 49,
            SHUTDOWN_CC = 50,
            UNUSED2 = 51,
            USER_INACTIVE = 52,
            XPCONNECT_SHUTDOWN = 53,
            DOCSHELL = 54,
            HTML_PARSER = 55,
            DOM_TESTUTILS = 56,
            RESERVED2 = 91,
            RESERVED3 = 92,
            RESERVED4 = 93,
            RESERVED5 = 94,
            RESERVED6 = 95,
            RESERVED7 = 96,
            RESERVED8 = 97,
            RESERVED9 = 98,
            NO_REASON = 99,
            NUM_REASONS = 100,
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum GCProgress {
            GC_CYCLE_BEGIN = 0,
            GC_SLICE_BEGIN = 1,
            GC_SLICE_END = 2,
            GC_CYCLE_END = 3,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct GCDescription {
            pub isZone_: bool,
            pub isComplete_: bool,
            pub options_: root::JS::GCOptions,
            pub reason_: root::JS::GCReason,
        }
        pub type GCSliceCallback = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                progress: root::JS::GCProgress,
                desc: *const root::JS::GCDescription,
            ),
        >;
        pub unsafe fn SetGCSliceCallback(
            cx: *mut root::JSContext,
            callback: root::JS::GCSliceCallback,
        ) -> root::JS::GCSliceCallback {
            todo!("SetGCSliceCallback")
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct AutoRequireNoGC {
            pub _address: u8,
        }
        pub unsafe fn ClearKeptObjects(cx: *mut root::JSContext) {
            todo!("ClearKeptObjects")
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ExceptionStackBehavior {
            DoNotCapture = 0,
            Capture = 1,
        }
        #[repr(C)]
        pub struct BorrowedErrorReport {
            pub owner_: root::JS::Rooted<*mut root::JSObject>,
            pub report_: *mut root::JSErrorReport,
        }
        pub unsafe fn CurrentGlobalOrNull(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("CurrentGlobalOrNull")
        }
        pub unsafe fn CurrentGlobal(
            cx: *mut root::JSContext,
        ) -> *const *mut root::JSObject {
            todo!("CurrentGlobal")
        }
        pub unsafe fn GetNonCCWObjectGlobal(
            obj: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("GetNonCCWObjectGlobal")
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum OnNewGlobalHookOption {
            FireOnNewGlobalHook = 0,
            DontFireOnNewGlobalHook = 1,
        }
        pub unsafe fn MapSize(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
        ) -> u32 {
            todo!("MapSize")
        }
        pub unsafe fn MapEntries(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            rval: root::JS::MutableHandleValue,
        ) -> bool {
            todo!("MapEntries")
        }
        pub unsafe fn SetSize(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
        ) -> u32 {
            todo!("SetSize")
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum MemoryUse {
            XPCWrappedNative = 0,
            DOMBinding = 1,
            CTypeFFIType = 2,
            CTypeFFITypeElements = 3,
            CTypeFunctionInfo = 4,
            CTypeFieldInfo = 5,
            CDataBufferPtr = 6,
            CDataBuffer = 7,
            CClosureInfo = 8,
            CTypesInt64 = 9,
            Embedding1 = 10,
            Embedding2 = 11,
            Embedding3 = 12,
            Embedding4 = 13,
            Embedding5 = 14,
        }
        pub unsafe fn AddAssociatedMemory(
            obj: *mut root::JSObject,
            nbytes: usize,
            use_: root::JS::MemoryUse,
        ) {
            todo!("AddAssociatedMemory")
        }
        pub unsafe fn RemoveAssociatedMemory(
            obj: *mut root::JSObject,
            nbytes: usize,
            use_: root::JS::MemoryUse,
        ) {
            todo!("RemoveAssociatedMemory")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum RuntimeCode {
            JS = 0,
            WASM = 1,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum CompilationType {
            DirectEval = 0,
            IndirectEval = 1,
            Function = 2,
            Undefined = 3,
        }
        pub type IdVector = u8;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct PropertyDescriptor {
            pub _bitfield_align_1: [u8; 0],
            pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 2usize]>,
            pub getter_: *mut root::JSObject,
            pub setter_: *mut root::JSObject,
            pub value_: root::JS::Value,
        }
        impl PropertyDescriptor {
            #[inline]
            pub fn hasConfigurable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
            }
            #[inline]
            pub fn configurable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
            }
            #[inline]
            pub fn hasEnumerable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(2usize, 1u8) as u8) }
            }
            #[inline]
            pub fn enumerable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(3usize, 1u8) as u8) }
            }
            #[inline]
            pub fn hasWritable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(4usize, 1u8) as u8) }
            }
            #[inline]
            pub fn writable_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(5usize, 1u8) as u8) }
            }
            #[inline]
            pub fn hasValue_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(6usize, 1u8) as u8) }
            }
            #[inline]
            pub fn hasGetter_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(7usize, 1u8) as u8) }
            }
            #[inline]
            pub fn hasSetter_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(8usize, 1u8) as u8) }
            }
            #[inline]
            pub fn resolving_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(9usize, 1u8) as u8) }
            }
            #[inline]
            pub fn new_bitfield_1(
                hasConfigurable_: bool,
                configurable_: bool,
                hasEnumerable_: bool,
                enumerable_: bool,
                hasWritable_: bool,
                writable_: bool,
                hasValue_: bool,
                hasGetter_: bool,
                hasSetter_: bool,
                resolving_: bool,
            ) -> root::__BindgenBitfieldUnit<[u8; 2usize]> {
                let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<
                    [u8; 2usize],
                > = Default::default();
                __bindgen_bitfield_unit
                    .set(
                        0usize,
                        1u8,
                        {
                            let hasConfigurable_: u8 = unsafe {
                                ::std::mem::transmute(hasConfigurable_)
                            };
                            hasConfigurable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        1usize,
                        1u8,
                        {
                            let configurable_: u8 = unsafe {
                                ::std::mem::transmute(configurable_)
                            };
                            configurable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        2usize,
                        1u8,
                        {
                            let hasEnumerable_: u8 = unsafe {
                                ::std::mem::transmute(hasEnumerable_)
                            };
                            hasEnumerable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        3usize,
                        1u8,
                        {
                            let enumerable_: u8 = unsafe {
                                ::std::mem::transmute(enumerable_)
                            };
                            enumerable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        4usize,
                        1u8,
                        {
                            let hasWritable_: u8 = unsafe {
                                ::std::mem::transmute(hasWritable_)
                            };
                            hasWritable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        5usize,
                        1u8,
                        {
                            let writable_: u8 = unsafe {
                                ::std::mem::transmute(writable_)
                            };
                            writable_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        6usize,
                        1u8,
                        {
                            let hasValue_: u8 = unsafe {
                                ::std::mem::transmute(hasValue_)
                            };
                            hasValue_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        7usize,
                        1u8,
                        {
                            let hasGetter_: u8 = unsafe {
                                ::std::mem::transmute(hasGetter_)
                            };
                            hasGetter_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        8usize,
                        1u8,
                        {
                            let hasSetter_: u8 = unsafe {
                                ::std::mem::transmute(hasSetter_)
                            };
                            hasSetter_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        9usize,
                        1u8,
                        {
                            let resolving_: u8 = unsafe {
                                ::std::mem::transmute(resolving_)
                            };
                            resolving_ as u64
                        },
                    );
                __bindgen_bitfield_unit
            }
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum SymbolCode {
            isConcatSpreadable = 0,
            iterator = 1,
            match_ = 2,
            replace = 3,
            search = 4,
            species = 5,
            hasInstance = 6,
            split = 7,
            toPrimitive = 8,
            toStringTag = 9,
            unscopables = 10,
            asyncIterator = 11,
            matchAll = 12,
            dispose = 13,
            asyncDispose = 14,
            Limit = 15,
            WellKnownAPILimit = 2147483648,
            PrivateNameSymbol = 4294967293,
            InSymbolRegistry = 4294967294,
            UniqueSymbol = 4294967295,
        }
        pub unsafe fn GetWellKnownSymbol(
            cx: *mut root::JSContext,
            which: root::JS::SymbolCode,
        ) -> *mut root::JS::Symbol {
            todo!("GetWellKnownSymbol")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum CompartmentIterResult {
            KeepGoing = 0,
            Stop = 1,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum CompartmentSpecifier {
            NewCompartmentInSystemZone = 0,
            NewCompartmentInExistingZone = 1,
            NewCompartmentAndZone = 2,
            ExistingCompartment = 3,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct LocaleString {
            pub _base: root::js::RefCounted,
            pub chars_: *const ::std::os::raw::c_char,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct TimeZoneString {
            pub _base: root::js::RefCounted,
            pub chars_: *const ::std::os::raw::c_char,
        }
        #[repr(C)]
        #[derive(Copy, Clone)]
        pub struct RealmCreationOptions {
            pub traceGlobal_: root::JSTraceOp,
            pub compSpec_: root::JS::CompartmentSpecifier,
            pub __bindgen_anon_1: root::JS::RealmCreationOptions__bindgen_ty_1,
            pub profilerRealmID_: u64,
            pub invisibleToDebugger_: bool,
            pub preserveJitCode_: bool,
            pub sharedMemoryAndAtomics_: bool,
            pub defineSharedArrayBufferConstructor_: bool,
            pub coopAndCoep_: bool,
            pub toSource_: bool,
            pub secureContext_: bool,
            pub freezeBuiltins_: bool,
            pub alwaysUseFdlibm_: bool,
        }
        #[repr(C)]
        #[derive(Copy, Clone)]
        pub union RealmCreationOptions__bindgen_ty_1 {
            pub comp_: *mut root::JS::Compartment,
            pub zone_: *mut root::JS::Zone,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct RealmBehaviors {
            pub localeOverride_: root::RefPtr<root::JS::LocaleString>,
            pub timeZoneOverride_: root::RefPtr<root::JS::TimeZoneString>,
            pub rtpCallerType: root::__BindgenOpaqueArray<u8, 2usize>,
            pub discardSource_: bool,
            pub clampAndJitterTime_: bool,
            pub isNonLive_: bool,
        }
        #[repr(C)]
        pub struct RealmOptions {
            pub creationOptions_: root::JS::RealmCreationOptions,
            pub behaviors_: root::JS::RealmBehaviors,
        }
        pub unsafe fn SetScriptPrivate(
            script: *mut root::JSScript,
            value: *const root::JS::Value,
        ) {
            todo!("SetScriptPrivate")
        }
        pub type ScriptPrivateReferenceHook = ::std::option::Option<
            unsafe extern "C" fn(arg1: *const root::JS::Value),
        >;
        pub unsafe fn SetScriptPrivateReferenceHooks(
            rt: *mut root::JSRuntime,
            addRefHook: root::JS::ScriptPrivateReferenceHook,
            releaseHook: root::JS::ScriptPrivateReferenceHook,
        ) {
            todo!("SetScriptPrivateReferenceHooks")
        }
        pub type StackCapture = root::__BindgenOpaqueArray<u64, 4usize>;
        pub unsafe fn CaptureCurrentStack(
            cx: *mut root::JSContext,
            stackp: root::JS::MutableHandleObject,
            capture: *mut root::JS::StackCapture,
            startAfter: root::JS::HandleObject,
        ) -> bool {
            todo!("CaptureCurrentStack")
        }
        pub unsafe fn BuildStackString(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            stack: root::JS::HandleObject,
            stringp: root::JS::MutableHandleString,
            indent: usize,
            stackFormat: root::js::StackFormat,
        ) -> bool {
            todo!("BuildStackString")
        }
        #[repr(C)]
        pub struct StreamConsumer__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct StreamConsumer {
            pub vtable_: *const StreamConsumer__bindgen_vtable,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum MimeType {
            Wasm = 0,
        }
        pub type ConsumeStreamCallback = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSContext,
                arg2: root::JS::HandleObject,
                arg3: root::JS::MimeType,
                arg4: *mut root::JS::StreamConsumer,
            ) -> bool,
        >;
        pub type ReportStreamErrorCallback = ::std::option::Option<
            unsafe extern "C" fn(arg1: *mut root::JSContext, arg2: usize),
        >;
        pub unsafe fn InitConsumeStreamCallback(
            cx: *mut root::JSContext,
            consume: root::JS::ConsumeStreamCallback,
            report: root::JS::ReportStreamErrorCallback,
        ) {
            todo!("InitConsumeStreamCallback")
        }
        pub type Stencil = root::js::frontend::InitialStencilAndDelazifications;
        pub unsafe fn NewWeakMapObject(cx: *mut root::JSContext) -> *mut root::JSObject {
            todo!("NewWeakMapObject")
        }
        pub unsafe fn IsWeakMapObject(obj: *mut root::JSObject) -> bool {
            todo!("IsWeakMapObject")
        }
        pub unsafe fn GetWeakMapEntry(
            cx: *mut root::JSContext,
            mapObj: root::JS::HandleObject,
            key: root::JS::HandleValue,
            val: root::JS::MutableHandleValue,
        ) -> bool {
            todo!("GetWeakMapEntry")
        }
        pub unsafe fn SetWeakMapEntry(
            cx: *mut root::JSContext,
            mapObj: root::JS::HandleObject,
            key: root::JS::HandleValue,
            val: root::JS::HandleValue,
        ) -> bool {
            todo!("SetWeakMapEntry")
        }
        pub unsafe fn ToPrimitive(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            hint: root::JSType,
            vp: root::JS::MutableHandleValue,
        ) -> bool {
            todo!("ToPrimitive")
        }
        pub unsafe fn GetScriptedCallerGlobal(
            cx: *mut root::JSContext,
        ) -> *mut root::JSObject {
            todo!("GetScriptedCallerGlobal")
        }
        pub unsafe fn HideScriptedCaller(cx: *mut root::JSContext) {
            todo!("HideScriptedCaller")
        }
        pub unsafe fn UnhideScriptedCaller(cx: *mut root::JSContext) {
            todo!("UnhideScriptedCaller")
        }
        pub unsafe fn NewArrayBuffer(
            cx: *mut root::JSContext,
            nbytes: usize,
        ) -> *mut root::JSObject {
            todo!("NewArrayBuffer")
        }
        pub type BufferContentsFreeFunc = ::std::option::Option<
            unsafe extern "C" fn(
                contents: *mut ::std::os::raw::c_void,
                userData: *mut ::std::os::raw::c_void,
            ),
        >;
        pub unsafe fn IsArrayBufferObject(obj: *mut root::JSObject) -> bool {
            todo!("IsArrayBufferObject")
        }
        pub unsafe fn IsDetachedArrayBufferObject(obj: *mut root::JSObject) -> bool {
            todo!("IsDetachedArrayBufferObject")
        }
        pub unsafe fn UnwrapArrayBuffer(
            obj: *mut root::JSObject,
        ) -> *mut root::JSObject {
            todo!("UnwrapArrayBuffer")
        }
        pub unsafe fn GetArrayBufferByteLength(obj: *mut root::JSObject) -> usize {
            todo!("GetArrayBufferByteLength")
        }
        pub unsafe fn GetArrayBufferLengthAndData(
            obj: *mut root::JSObject,
            length: *mut usize,
            isSharedMemory: *mut bool,
            data: *mut *mut u8,
        ) {
            todo!("GetArrayBufferLengthAndData")
        }
        pub unsafe fn GetArrayBufferData(
            obj: *mut root::JSObject,
            isSharedMemory: *mut bool,
            arg1: *const root::JS::AutoRequireNoGC,
        ) -> *mut u8 {
            todo!("GetArrayBufferData")
        }
        pub unsafe fn DetachArrayBuffer(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
        ) -> bool {
            todo!("DetachArrayBuffer")
        }
        pub unsafe fn HasDefinedArrayBufferDetachKey(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            isDefined: *mut bool,
        ) -> bool {
            todo!("HasDefinedArrayBufferDetachKey")
        }
        pub unsafe fn StealArrayBufferContents(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
        ) -> *mut ::std::os::raw::c_void {
            todo!("StealArrayBufferContents")
        }
        pub unsafe fn ArrayBufferCopyData(
            cx: *mut root::JSContext,
            toBlock: root::JS::Handle<*mut root::JSObject>,
            toIndex: usize,
            fromBlock: root::JS::Handle<*mut root::JSObject>,
            fromIndex: usize,
            count: usize,
        ) -> bool {
            todo!("ArrayBufferCopyData")
        }
        pub unsafe fn ArrayBufferClone(
            cx: *mut root::JSContext,
            srcBuffer: root::JS::Handle<*mut root::JSObject>,
            srcByteOffset: usize,
            srcLength: usize,
        ) -> *mut root::JSObject {
            todo!("ArrayBufferClone")
        }
        pub type BuildIdCharVector = u8;
        pub type BuildIdOp = ::std::option::Option<
            unsafe extern "C" fn(buildId: *mut root::JS::BuildIdCharVector) -> bool,
        >;
        pub unsafe fn SetProcessBuildIdOp(buildIdOp: root::JS::BuildIdOp) {
            todo!("SetProcessBuildIdOp")
        }
        pub unsafe fn Evaluate(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<u16>,
            rval: root::JS::MutableHandle<root::JS::Value>,
        ) -> bool {
            todo!("Evaluate")
        }
        pub unsafe fn Evaluate2(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<root::mozilla::Utf8Unit>,
            rval: root::JS::MutableHandle<root::JS::Value>,
        ) -> bool {
            todo!("Evaluate2")
        }
        pub unsafe fn Compile(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<u16>,
        ) -> *mut root::JSScript {
            todo!("Compile")
        }
        pub unsafe fn Compile1(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<root::mozilla::Utf8Unit>,
        ) -> *mut root::JSScript {
            todo!("Compile1")
        }
        pub unsafe fn CompileFunction(
            cx: *mut root::JSContext,
            envChain: *const root::JS::EnvironmentChain,
            options: *const root::JS::ReadOnlyCompileOptions,
            name: *const ::std::os::raw::c_char,
            nargs: ::std::os::raw::c_uint,
            argnames: *const *const ::std::os::raw::c_char,
            srcBuf: *mut root::JS::SourceText<u16>,
        ) -> *mut root::JSFunction {
            todo!("CompileFunction")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ContextOptions {
            pub _bitfield_align_1: [u8; 0],
            pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 2usize]>,
            pub compileOptions_: root::JS::PrefableCompileOptions,
        }
        impl ContextOptions {
            #[inline]
            pub fn wasm_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
            }
            #[inline]
            pub fn set_wasm_(&mut self, val: bool) {
                unsafe {
                    let val: u8 = ::std::mem::transmute(val);
                    self._bitfield_1.set(0usize, 1u8, val as u64)
                }
            }
            #[inline]
            pub fn wasmForTrustedPrinciples_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
            }
            #[inline]
            pub fn wasmBaseline_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(2usize, 1u8) as u8) }
            }
            #[inline]
            pub fn set_wasmBaseline_(&mut self, val: bool) {
                unsafe {
                    let val: u8 = ::std::mem::transmute(val);
                    self._bitfield_1.set(2usize, 1u8, val as u64)
                }
            }
            #[inline]
            pub fn wasmIon_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(3usize, 1u8) as u8) }
            }
            #[inline]
            pub fn set_wasmIon_(&mut self, val: bool) {
                unsafe {
                    let val: u8 = ::std::mem::transmute(val);
                    self._bitfield_1.set(3usize, 1u8, val as u64)
                }
            }
            #[inline]
            pub fn testWasmAwaitTier2_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(4usize, 1u8) as u8) }
            }
            #[inline]
            pub fn wasmDisablesDenormals_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(5usize, 1u8) as u8) }
            }
            #[inline]
            pub fn disableIon_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(6usize, 1u8) as u8) }
            }
            #[inline]
            pub fn disableEvalSecurityChecks_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(7usize, 1u8) as u8) }
            }
            #[inline]
            pub fn disableFilenameSecurityChecks_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(8usize, 1u8) as u8) }
            }
            #[inline]
            pub fn asyncStack_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(9usize, 1u8) as u8) }
            }
            #[inline]
            pub fn asyncStackCaptureDebuggeeOnly_(&self) -> bool {
                unsafe {
                    ::std::mem::transmute(self._bitfield_1.get(10usize, 1u8) as u8)
                }
            }
            #[inline]
            pub fn set_asyncStackCaptureDebuggeeOnly_(&mut self, val: bool) {
                unsafe {
                    let val: u8 = ::std::mem::transmute(val);
                    self._bitfield_1.set(10usize, 1u8, val as u64)
                }
            }
            #[inline]
            pub fn throwOnDebuggeeWouldRun_(&self) -> bool {
                unsafe {
                    ::std::mem::transmute(self._bitfield_1.get(11usize, 1u8) as u8)
                }
            }
            #[inline]
            pub fn dumpStackOnDebuggeeWouldRun_(&self) -> bool {
                unsafe {
                    ::std::mem::transmute(self._bitfield_1.get(12usize, 1u8) as u8)
                }
            }
            #[inline]
            pub fn fuzzing_(&self) -> bool {
                unsafe {
                    ::std::mem::transmute(self._bitfield_1.get(13usize, 1u8) as u8)
                }
            }
            #[inline]
            pub fn new_bitfield_1(
                wasm_: bool,
                wasmForTrustedPrinciples_: bool,
                wasmBaseline_: bool,
                wasmIon_: bool,
                testWasmAwaitTier2_: bool,
                wasmDisablesDenormals_: bool,
                disableIon_: bool,
                disableEvalSecurityChecks_: bool,
                disableFilenameSecurityChecks_: bool,
                asyncStack_: bool,
                asyncStackCaptureDebuggeeOnly_: bool,
                throwOnDebuggeeWouldRun_: bool,
                dumpStackOnDebuggeeWouldRun_: bool,
                fuzzing_: bool,
            ) -> root::__BindgenBitfieldUnit<[u8; 2usize]> {
                let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<
                    [u8; 2usize],
                > = Default::default();
                __bindgen_bitfield_unit
                    .set(
                        0usize,
                        1u8,
                        {
                            let wasm_: u8 = unsafe { ::std::mem::transmute(wasm_) };
                            wasm_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        1usize,
                        1u8,
                        {
                            let wasmForTrustedPrinciples_: u8 = unsafe {
                                ::std::mem::transmute(wasmForTrustedPrinciples_)
                            };
                            wasmForTrustedPrinciples_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        2usize,
                        1u8,
                        {
                            let wasmBaseline_: u8 = unsafe {
                                ::std::mem::transmute(wasmBaseline_)
                            };
                            wasmBaseline_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        3usize,
                        1u8,
                        {
                            let wasmIon_: u8 = unsafe {
                                ::std::mem::transmute(wasmIon_)
                            };
                            wasmIon_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        4usize,
                        1u8,
                        {
                            let testWasmAwaitTier2_: u8 = unsafe {
                                ::std::mem::transmute(testWasmAwaitTier2_)
                            };
                            testWasmAwaitTier2_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        5usize,
                        1u8,
                        {
                            let wasmDisablesDenormals_: u8 = unsafe {
                                ::std::mem::transmute(wasmDisablesDenormals_)
                            };
                            wasmDisablesDenormals_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        6usize,
                        1u8,
                        {
                            let disableIon_: u8 = unsafe {
                                ::std::mem::transmute(disableIon_)
                            };
                            disableIon_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        7usize,
                        1u8,
                        {
                            let disableEvalSecurityChecks_: u8 = unsafe {
                                ::std::mem::transmute(disableEvalSecurityChecks_)
                            };
                            disableEvalSecurityChecks_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        8usize,
                        1u8,
                        {
                            let disableFilenameSecurityChecks_: u8 = unsafe {
                                ::std::mem::transmute(disableFilenameSecurityChecks_)
                            };
                            disableFilenameSecurityChecks_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        9usize,
                        1u8,
                        {
                            let asyncStack_: u8 = unsafe {
                                ::std::mem::transmute(asyncStack_)
                            };
                            asyncStack_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        10usize,
                        1u8,
                        {
                            let asyncStackCaptureDebuggeeOnly_: u8 = unsafe {
                                ::std::mem::transmute(asyncStackCaptureDebuggeeOnly_)
                            };
                            asyncStackCaptureDebuggeeOnly_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        11usize,
                        1u8,
                        {
                            let throwOnDebuggeeWouldRun_: u8 = unsafe {
                                ::std::mem::transmute(throwOnDebuggeeWouldRun_)
                            };
                            throwOnDebuggeeWouldRun_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        12usize,
                        1u8,
                        {
                            let dumpStackOnDebuggeeWouldRun_: u8 = unsafe {
                                ::std::mem::transmute(dumpStackOnDebuggeeWouldRun_)
                            };
                            dumpStackOnDebuggeeWouldRun_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        13usize,
                        1u8,
                        {
                            let fuzzing_: u8 = unsafe {
                                ::std::mem::transmute(fuzzing_)
                            };
                            fuzzing_ as u64
                        },
                    );
                __bindgen_bitfield_unit
            }
        }
        pub unsafe fn ContextOptionsRef(
            cx: *mut root::JSContext,
        ) -> *mut root::JS::ContextOptions {
            todo!("ContextOptionsRef")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ClippedTime {
            pub t: f64,
        }
        pub unsafe fn NewDateObject(
            cx: *mut root::JSContext,
            time: root::JS::ClippedTime,
        ) -> *mut root::JSObject {
            todo!("NewDateObject")
        }
        pub unsafe fn ObjectIsDate(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            isDate: *mut bool,
        ) -> bool {
            todo!("ObjectIsDate")
        }
        #[repr(u8)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum SupportUnscopables {
            No = 0,
            Yes = 1,
        }
        #[repr(C)]
        #[repr(align(8))]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct EnvironmentChain {
            pub _bindgen_opaque_blob: [u64; 16usize],
        }
        pub unsafe fn SameValue(
            cx: *mut root::JSContext,
            v1: root::JS::Handle<root::JS::Value>,
            v2: root::JS::Handle<root::JS::Value>,
            same: *mut bool,
        ) -> bool {
            todo!("SameValue")
        }
        #[repr(C)]
        pub struct ForOfIterator {
            pub cx_: *mut root::JSContext,
            pub iterator: root::JS::Rooted<*mut root::JSObject>,
            pub nextMethod: root::JS::Rooted<root::JS::Value>,
            pub index: u32,
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ForOfIterator_NonIterableBehavior {
            ThrowOnNonIterable = 0,
            AllowNonIterable = 1,
        }
        pub type SelfHostedCache = root::__BindgenOpaqueArray<u64, 2usize>;
        pub type SelfHostedWriter = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSContext,
                arg2: root::JS::SelfHostedCache,
            ) -> bool,
        >;
        pub unsafe fn InitSelfHostedCode(
            cx: *mut root::JSContext,
            cache: root::JS::SelfHostedCache,
            writer: root::JS::SelfHostedWriter,
        ) -> bool {
            todo!("InitSelfHostedCode")
        }
        pub unsafe fn DisableJitBackend() {
            todo!("DisableJitBackend")
        }
        pub unsafe fn ToJSON(
            cx: *mut root::JSContext,
            value: root::JS::Handle<root::JS::Value>,
            replacer: root::JS::Handle<*mut root::JSObject>,
            space: root::JS::Handle<root::JS::Value>,
            callback: root::JSONWriteCallback,
            data: *mut ::std::os::raw::c_void,
        ) -> bool {
            todo!("ToJSON")
        }
        #[repr(C)]
        pub struct JSONParseHandler__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct JSONParseHandler {
            pub vtable_: *const JSONParseHandler__bindgen_vtable,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct TabSizes {
            pub objects_: usize,
            pub strings_: usize,
            pub private_: usize,
            pub other_: usize,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ServoSizes {
            pub gcHeapUsed: usize,
            pub gcHeapUnused: usize,
            pub gcHeapAdmin: usize,
            pub gcHeapDecommitted: usize,
            pub mallocHeap: usize,
            pub nonHeap: usize,
        }
        #[repr(C)]
        pub struct ObjectPrivateVisitor__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ObjectPrivateVisitor {
            pub vtable_: *const ObjectPrivateVisitor__bindgen_vtable,
            pub getISupports_: root::JS::ObjectPrivateVisitor_GetISupportsFun,
        }
        pub type ObjectPrivateVisitor_GetISupportsFun = ::std::option::Option<
            unsafe extern "C" fn(
                obj: *mut root::JSObject,
                iface: *mut *mut root::nsISupports,
            ) -> bool,
        >;
        impl root::JS::ModuleType {
            pub const JavaScriptOrWasm: root::JS::ModuleType = ModuleType::JavaScript;
        }
        impl root::JS::ModuleType {
            pub const Limit: root::JS::ModuleType = ModuleType::Text;
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ModuleType {
            Unknown = 0,
            JavaScript = 1,
            JSON = 2,
            CSS = 3,
            Bytes = 4,
            Text = 5,
        }
        pub type ModuleLoadHook = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                referrer: root::JS::Handle<*mut root::JSScript>,
                moduleRequest: root::JS::Handle<*mut root::JSObject>,
                hostDefined: root::JS::Handle<root::JS::Value>,
                payload: root::JS::Handle<root::JS::Value>,
                lineNumber: u32,
                columnNumber: root::JS::ColumnNumberOneOrigin,
            ) -> bool,
        >;
        pub unsafe fn GetModuleLoadHook(
            rt: *mut root::JSRuntime,
        ) -> root::JS::ModuleLoadHook {
            todo!("GetModuleLoadHook")
        }
        pub unsafe fn SetModuleLoadHook(
            rt: *mut root::JSRuntime,
            func: root::JS::ModuleLoadHook,
        ) {
            todo!("SetModuleLoadHook")
        }
        pub type LoadModuleResolvedCallback = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                arg1: root::JS::Handle<root::JS::Value>,
            ) -> bool,
        >;
        pub type LoadModuleRejectedCallback = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                hostDefined: root::JS::Handle<root::JS::Value>,
                error: root::JS::Handle<root::JS::Value>,
            ) -> bool,
        >;
        pub unsafe fn LoadRequestedModules(
            cx: *mut root::JSContext,
            module: root::JS::Handle<*mut root::JSObject>,
            hostDefined: root::JS::Handle<root::JS::Value>,
            resolved: root::JS::LoadModuleResolvedCallback,
            rejected: root::JS::LoadModuleRejectedCallback,
        ) -> bool {
            todo!("LoadRequestedModules")
        }
        pub unsafe fn LoadRequestedModules1(
            cx: *mut root::JSContext,
            module: root::JS::Handle<*mut root::JSObject>,
            hostDefined: root::JS::Handle<root::JS::Value>,
            promiseOut: root::JS::MutableHandle<*mut root::JSObject>,
        ) -> bool {
            todo!("LoadRequestedModules1")
        }
        pub type ModuleMetadataHook = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                moduleRecord: root::JS::Handle<*mut root::JSObject>,
                metaObject: root::JS::Handle<*mut root::JSObject>,
            ) -> bool,
        >;
        pub unsafe fn SetModuleMetadataHook(
            rt: *mut root::JSRuntime,
            func: root::JS::ModuleMetadataHook,
        ) {
            todo!("SetModuleMetadataHook")
        }
        pub unsafe fn FinishLoadingImportedModule(
            cx: *mut root::JSContext,
            referrer: root::JS::Handle<*mut root::JSScript>,
            moduleRequest: root::JS::Handle<*mut root::JSObject>,
            payload: root::JS::Handle<root::JS::Value>,
            result: root::JS::Handle<*mut root::JSObject>,
            usePromise: bool,
        ) -> bool {
            todo!("FinishLoadingImportedModule")
        }
        pub unsafe fn FinishLoadingImportedModuleFailed(
            cx: *mut root::JSContext,
            payload: root::JS::Handle<root::JS::Value>,
            error: root::JS::Handle<root::JS::Value>,
        ) -> bool {
            todo!("FinishLoadingImportedModuleFailed")
        }
        pub unsafe fn FinishLoadingImportedModuleFailedWithPendingException(
            cx: *mut root::JSContext,
            payload: root::JS::Handle<root::JS::Value>,
        ) -> bool {
            todo!("FinishLoadingImportedModuleFailedWithPendingException")
        }
        pub unsafe fn FinishLoadingDynamicImportedModule(
            cx: *mut root::JSContext,
            referrer: root::JS::Handle<*mut root::JSScript>,
            moduleRequest: root::JS::Handle<*mut root::JSObject>,
            payload: root::JS::Handle<root::JS::Value>,
            result: root::JS::Handle<*mut root::JSObject>,
        ) -> bool {
            todo!("FinishLoadingDynamicImportedModule")
        }
        pub unsafe fn CompileModule1(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<root::mozilla::Utf8Unit>,
        ) -> *mut root::JSObject {
            todo!("CompileModule1")
        }
        pub unsafe fn CompileJsonModule1(
            cx: *mut root::JSContext,
            options: *const root::JS::ReadOnlyCompileOptions,
            srcBuf: *mut root::JS::SourceText<root::mozilla::Utf8Unit>,
        ) -> *mut root::JSObject {
            todo!("CompileJsonModule1")
        }
        pub unsafe fn CreateDefaultExportSyntheticModule(
            cx: *mut root::JSContext,
            defaultExport: root::JS::Handle<root::JS::Value>,
        ) -> *mut root::JSObject {
            todo!("CreateDefaultExportSyntheticModule")
        }
        pub unsafe fn SetModulePrivate(
            module: *mut root::JSObject,
            value: *const root::JS::Value,
        ) {
            todo!("SetModulePrivate")
        }
        pub unsafe fn ModuleLink(
            cx: *mut root::JSContext,
            moduleRecord: root::JS::Handle<*mut root::JSObject>,
        ) -> bool {
            todo!("ModuleLink")
        }
        pub unsafe fn ModuleEvaluate(
            cx: *mut root::JSContext,
            moduleRecord: root::JS::Handle<*mut root::JSObject>,
            rval: root::JS::MutableHandleValue,
        ) -> bool {
            todo!("ModuleEvaluate")
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum ModuleErrorBehaviour {
            ReportModuleErrorsAsync = 0,
            ThrowModuleErrorsSync = 1,
        }
        pub unsafe fn ThrowOnModuleEvaluationFailure(
            cx: *mut root::JSContext,
            evaluationPromise: root::JS::Handle<*mut root::JSObject>,
            errorBehaviour: root::JS::ModuleErrorBehaviour,
        ) -> bool {
            todo!("ThrowOnModuleEvaluationFailure")
        }
        pub unsafe fn GetModuleRequestSpecifier(
            cx: *mut root::JSContext,
            moduleRequestArg: root::JS::Handle<*mut root::JSObject>,
        ) -> *mut root::JSString {
            todo!("GetModuleRequestSpecifier")
        }
        pub unsafe fn GetModuleRequestType(
            cx: *mut root::JSContext,
            moduleRequestArg: root::JS::Handle<*mut root::JSObject>,
        ) -> root::JS::ModuleType {
            todo!("GetModuleRequestType")
        }
        pub unsafe fn GetModuleNamespace(
            cx: *mut root::JSContext,
            moduleRecord: root::JS::Handle<*mut root::JSObject>,
        ) -> *mut root::JSObject {
            todo!("GetModuleNamespace")
        }
        pub unsafe fn NewArrayObject(
            cx: *mut root::JSContext,
            contents: *const root::JS::HandleValueArray,
        ) -> *mut root::JSObject {
            todo!("NewArrayObject")
        }
        pub unsafe fn NewArrayObject1(
            cx: *mut root::JSContext,
            length: usize,
        ) -> *mut root::JSObject {
            todo!("NewArrayObject1")
        }
        pub unsafe fn IsArrayObject(
            cx: *mut root::JSContext,
            value: root::JS::Handle<root::JS::Value>,
            isArray: *mut bool,
        ) -> bool {
            todo!("IsArrayObject")
        }
        pub unsafe fn GetArrayLength(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            lengthp: *mut u32,
        ) -> bool {
            todo!("GetArrayLength")
        }
        pub unsafe fn SetArrayLength(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            length: u32,
        ) -> bool {
            todo!("SetArrayLength")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum IsArrayAnswer {
            Array = 0,
            NotArray = 1,
            RevokedProxy = 2,
        }
        pub type IsAcceptableThis = ::std::option::Option<
            unsafe extern "C" fn(v: root::JS::HandleValue) -> bool,
        >;
        pub type NativeImpl = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                args: *const root::JS::CallArgs,
            ) -> bool,
        >;
        pub unsafe fn GetBuiltinClass(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            cls: *mut root::js::ESClass,
        ) -> bool {
            todo!("GetBuiltinClass")
        }
        #[repr(C)]
        pub struct JobQueue__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct JobQueue {
            pub vtable_: *const JobQueue__bindgen_vtable,
        }
        pub unsafe fn SetJobQueue(
            cx: *mut root::JSContext,
            queue: *mut root::JS::JobQueue,
        ) {
            todo!("SetJobQueue")
        }
        pub unsafe fn GetJobQueue(cx: *mut root::JSContext) -> *mut root::JS::JobQueue {
            todo!("GetJobQueue")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum PromiseRejectionHandlingState {
            Unhandled = 0,
            Handled = 1,
        }
        pub type PromiseRejectionTrackerCallback = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                mutedErrors: bool,
                promise: root::JS::HandleObject,
                state: root::JS::PromiseRejectionHandlingState,
                data: *mut ::std::os::raw::c_void,
            ),
        >;
        pub unsafe fn SetPromiseRejectionTrackerCallback(
            cx: *mut root::JSContext,
            callback: root::JS::PromiseRejectionTrackerCallback,
            data: *mut ::std::os::raw::c_void,
        ) {
            todo!("SetPromiseRejectionTrackerCallback")
        }
        pub unsafe fn JobQueueIsEmpty(cx: *mut root::JSContext) {
            todo!("JobQueueIsEmpty")
        }
        pub unsafe fn JobQueueMayNotBeEmpty(cx: *mut root::JSContext) {
            todo!("JobQueueMayNotBeEmpty")
        }
        pub unsafe fn NewPromiseObject(
            cx: *mut root::JSContext,
            executor: root::JS::HandleObject,
        ) -> *mut root::JSObject {
            todo!("NewPromiseObject")
        }
        pub unsafe fn IsPromiseObject(obj: root::JS::HandleObject) -> bool {
            todo!("IsPromiseObject")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum PromiseState {
            Pending = 0,
            Fulfilled = 1,
            Rejected = 2,
        }
        pub unsafe fn GetPromiseState(
            promise: root::JS::HandleObject,
        ) -> root::JS::PromiseState {
            todo!("GetPromiseState")
        }
        pub unsafe fn GetPromiseIsHandled(promise: root::JS::HandleObject) -> bool {
            todo!("GetPromiseIsHandled")
        }
        pub unsafe fn SetAnyPromiseIsHandled(
            cx: *mut root::JSContext,
            promise: root::JS::HandleObject,
        ) -> bool {
            todo!("SetAnyPromiseIsHandled")
        }
        pub unsafe fn CallOriginalPromiseResolve(
            cx: *mut root::JSContext,
            resolutionValue: root::JS::HandleValue,
        ) -> *mut root::JSObject {
            todo!("CallOriginalPromiseResolve")
        }
        pub unsafe fn CallOriginalPromiseReject(
            cx: *mut root::JSContext,
            rejectionValue: root::JS::HandleValue,
        ) -> *mut root::JSObject {
            todo!("CallOriginalPromiseReject")
        }
        pub unsafe fn ResolvePromise(
            cx: *mut root::JSContext,
            promiseObj: root::JS::HandleObject,
            resolutionValue: root::JS::HandleValue,
        ) -> bool {
            todo!("ResolvePromise")
        }
        pub unsafe fn RejectPromise(
            cx: *mut root::JSContext,
            promiseObj: root::JS::HandleObject,
            rejectionValue: root::JS::HandleValue,
        ) -> bool {
            todo!("RejectPromise")
        }
        pub unsafe fn AddPromiseReactions(
            cx: *mut root::JSContext,
            promise: root::JS::HandleObject,
            onFulfilled: root::JS::HandleObject,
            onRejected: root::JS::HandleObject,
        ) -> bool {
            todo!("AddPromiseReactions")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum PromiseUserInputEventHandlingState {
            DontCare = 0,
            HadUserInteractionAtCreation = 1,
            DidntHaveUserInteractionAtCreation = 2,
        }
        pub unsafe fn GetPromiseUserInputEventHandlingState(
            promise: *mut root::JSObject,
        ) -> root::JS::PromiseUserInputEventHandlingState {
            todo!("GetPromiseUserInputEventHandlingState")
        }
        pub unsafe fn SetPromiseUserInputEventHandlingState(
            promise: root::JS::HandleObject,
            state: root::JS::PromiseUserInputEventHandlingState,
        ) -> bool {
            todo!("SetPromiseUserInputEventHandlingState")
        }
        #[repr(C)]
        pub struct Dispatchable__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct Dispatchable {
            pub vtable_: *const Dispatchable__bindgen_vtable,
            pub registered_: bool,
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum Dispatchable_MaybeShuttingDown {
            NotShuttingDown = 0,
            ShuttingDown = 1,
        }
        pub type AsyncTaskStartedCallback = ::std::option::Option<
            unsafe extern "C" fn(
                closure: *mut ::std::os::raw::c_void,
                dispatchable: *mut root::JS::Dispatchable,
            ),
        >;
        pub type AsyncTaskFinishedCallback = ::std::option::Option<
            unsafe extern "C" fn(
                closure: *mut ::std::os::raw::c_void,
                dispatchable: *mut root::JS::Dispatchable,
            ),
        >;
        pub const RegExpFlag_UnicodeSets: u8 = 128;
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct RegExpFlags {
            pub flags_: root::JS::RegExpFlags_Flag,
        }
        pub type RegExpFlags_Flag = u8;
        pub unsafe fn NewUCRegExpObject(
            cx: *mut root::JSContext,
            chars: *const u16,
            length: usize,
            flags: root::JS::RegExpFlags,
        ) -> *mut root::JSObject {
            todo!("NewUCRegExpObject")
        }
        pub unsafe fn ExecuteRegExpNoStatics(
            cx: *mut root::JSContext,
            reobj: root::JS::Handle<*mut root::JSObject>,
            chars: *const u16,
            length: usize,
            indexp: *mut usize,
            test: bool,
            rval: root::JS::MutableHandle<root::JS::Value>,
        ) -> bool {
            todo!("ExecuteRegExpNoStatics")
        }
        pub unsafe fn ObjectIsRegExp(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            isRegExp: *mut bool,
        ) -> bool {
            todo!("ObjectIsRegExp")
        }
        pub unsafe fn CheckRegExpSyntax(
            cx: *mut root::JSContext,
            chars: *const u16,
            length: usize,
            flags: root::JS::RegExpFlags,
            error: root::JS::MutableHandle<root::JS::Value>,
        ) -> bool {
            todo!("CheckRegExpSyntax")
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum SavedFrameResult {
            Ok = 0,
            AccessDenied = 1,
        }
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum SavedFrameSelfHosted {
            Include = 0,
            Exclude = 1,
        }
        pub unsafe fn GetSavedFrameSource(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            savedFrame: root::JS::Handle<*mut root::JSObject>,
            sourcep: root::JS::MutableHandle<*mut root::JSString>,
            selfHosted: root::JS::SavedFrameSelfHosted,
        ) -> root::JS::SavedFrameResult {
            todo!("GetSavedFrameSource")
        }
        pub unsafe fn GetSavedFrameLine(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            savedFrame: root::JS::Handle<*mut root::JSObject>,
            linep: *mut u32,
            selfHosted: root::JS::SavedFrameSelfHosted,
        ) -> root::JS::SavedFrameResult {
            todo!("GetSavedFrameLine")
        }
        pub unsafe fn GetSavedFrameColumn(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            savedFrame: root::JS::Handle<*mut root::JSObject>,
            columnp: *mut root::JS::TaggedColumnNumberOneOrigin,
            selfHosted: root::JS::SavedFrameSelfHosted,
        ) -> root::JS::SavedFrameResult {
            todo!("GetSavedFrameColumn")
        }
        pub unsafe fn GetSavedFrameFunctionDisplayName(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            savedFrame: root::JS::Handle<*mut root::JSObject>,
            namep: root::JS::MutableHandle<*mut root::JSString>,
            selfHosted: root::JS::SavedFrameSelfHosted,
        ) -> root::JS::SavedFrameResult {
            todo!("GetSavedFrameFunctionDisplayName")
        }
        pub unsafe fn GetSavedFrameParent(
            cx: *mut root::JSContext,
            principals: *mut root::JSPrincipals,
            savedFrame: root::JS::Handle<*mut root::JSObject>,
            parentp: root::JS::MutableHandle<*mut root::JSObject>,
            selfHosted: root::JS::SavedFrameSelfHosted,
        ) -> root::JS::SavedFrameResult {
            todo!("GetSavedFrameParent")
        }
        pub mod Scalar {
            #[allow(unused_imports)]
            use self::super::super::super::root;
            #[repr(u32)]
            #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
            pub enum Type {
                Int8 = 0,
                Uint8 = 1,
                Int16 = 2,
                Uint16 = 3,
                Int32 = 4,
                Uint32 = 5,
                Float32 = 6,
                Float64 = 7,
                Uint8Clamped = 8,
                BigInt64 = 9,
                BigUint64 = 10,
                Float16 = 11,
                MaxTypedArrayViewType = 12,
                Int64 = 13,
                Simd128 = 14,
            }
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct SourceText<Unit> {
            pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<Unit>>,
            pub units_: *const Unit,
            pub length_: u32,
            pub ownsUnits_: bool,
        }
        impl root::JS::StructuredCloneScope {
            pub const LastResolvedScope: root::JS::StructuredCloneScope = StructuredCloneScope::DifferentProcess;
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum StructuredCloneScope {
            SameProcess = 1,
            DifferentProcess = 2,
            DifferentProcessForIndexedDB = 3,
            Unassigned = 4,
            UnknownDestination = 5,
        }
        impl root::JS::TransferableOwnership {
            pub const SCTAG_TMO_ALLOC_DATA: root::JS::TransferableOwnership = TransferableOwnership::SCTAG_TMO_FIRST_OWNED;
        }
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum TransferableOwnership {
            SCTAG_TMO_UNFILLED = 0,
            SCTAG_TMO_UNOWNED = 1,
            SCTAG_TMO_FIRST_OWNED = 2,
            SCTAG_TMO_MAPPED_DATA = 3,
            SCTAG_TMO_CUSTOM = 4,
            SCTAG_TMO_USER_MIN = 5,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct CloneDataPolicy {
            pub allowIntraClusterClonableSharedObjects_: bool,
            pub allowSharedMemoryObjects_: bool,
        }
        pub type WarningReporter = ::std::option::Option<
            unsafe extern "C" fn(
                cx: *mut root::JSContext,
                report: *mut root::JSErrorReport,
            ),
        >;
        pub unsafe fn SetWarningReporter(
            cx: *mut root::JSContext,
            reporter: root::JS::WarningReporter,
        ) -> root::JS::WarningReporter {
            todo!("SetWarningReporter")
        }
        #[repr(C)]
        pub struct WasmModule__bindgen_vtable(::std::os::raw::c_void);
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct WasmModule {
            pub vtable_: *const WasmModule__bindgen_vtable,
            pub _base: root::js::AtomicRefCounted,
        }
        #[repr(C)]
        #[derive(Debug, PartialEq)]
        pub struct InstantiationStorage {
            pub gcOutput_: *mut root::js::frontend::PreallocatedCompilationGCOutput,
        }
        pub unsafe fn StencilRelease(stencil: *mut root::JS::Stencil) {
            todo!("StencilRelease")
        }
        pub unsafe fn InstantiateGlobalStencil(
            cx: *mut root::JSContext,
            options: *const root::JS::InstantiateOptions,
            stencil: *mut root::JS::Stencil,
            storage: *mut root::JS::InstantiationStorage,
        ) -> *mut root::JSScript {
            todo!("InstantiateGlobalStencil")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct FrontendContextCreationOptions {
            pub shareScriptData: bool,
        }
        pub unsafe fn NewFrontendContext(
            options: *const root::JS::FrontendContextCreationOptions,
        ) -> *mut root::JS::FrontendContext {
            todo!("NewFrontendContext")
        }
        pub unsafe fn DestroyFrontendContext(fc: *mut root::JS::FrontendContext) {
            todo!("DestroyFrontendContext")
        }
        pub unsafe fn SetNativeStackQuota(
            fc: *mut root::JS::FrontendContext,
            stackSize: root::JS::NativeStackSize,
        ) {
            todo!("SetNativeStackQuota")
        }
        pub unsafe fn ThreadStackQuotaForSize(
            stackSize: usize,
        ) -> root::JS::NativeStackSize {
            todo!("ThreadStackQuotaForSize")
        }
        pub unsafe fn HadFrontendErrors(fc: *mut root::JS::FrontendContext) -> bool {
            todo!("HadFrontendErrors")
        }
        pub unsafe fn ConvertFrontendErrorsToRuntimeErrors(
            cx: *mut root::JSContext,
            fc: *mut root::JS::FrontendContext,
            options: *const root::JS::ReadOnlyCompileOptions,
        ) -> bool {
            todo!("ConvertFrontendErrorsToRuntimeErrors")
        }
        pub unsafe fn PrepareForInstantiate(
            fc: *mut root::JS::FrontendContext,
            stencil: *mut root::JS::Stencil,
            storage: *mut root::JS::InstantiationStorage,
        ) -> bool {
            todo!("PrepareForInstantiate")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ArrayBufferOrView {
            pub obj: *mut root::JSObject,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ArrayBuffer {
            pub _base: root::JS::ArrayBufferOrView,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct ArrayBufferView {
            pub _base: root::JS::ArrayBufferOrView,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct DataView {
            pub _base: root::JS::ArrayBufferView,
        }
        pub type Int8Array = u64;
        pub type Uint8Array = u64;
        pub type Int16Array = u64;
        pub type Uint16Array = u64;
        pub type Int32Array = u64;
        pub type Uint32Array = u64;
        pub type Float32Array = u64;
        pub type Float64Array = u64;
        pub type Uint8ClampedArray = u64;
        pub type BigInt64Array = u64;
        pub type BigUint64Array = u64;
        pub type Float16Array = u64;
        #[repr(i32)]
        #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
        pub enum DOMProxyShadowsResult {
            ShadowCheckFailed = 0,
            Shadows = 1,
            DoesntShadow = 2,
            DoesntShadowUnique = 3,
            ShadowsViaDirectExpando = 4,
            ShadowsViaIndirectExpando = 5,
        }
        pub type DOMProxyShadowsCheck = ::std::option::Option<
            unsafe extern "C" fn(
                arg1: *mut root::JSContext,
                arg2: root::JS::Handle<*mut root::JSObject>,
                arg3: root::JS::Handle<root::JS::PropertyKey>,
            ) -> root::JS::DOMProxyShadowsResult,
        >;
        pub unsafe fn SetDOMProxyInformation(
            domProxyHandlerFamily: *const ::std::os::raw::c_void,
            domProxyShadowsCheck: root::JS::DOMProxyShadowsCheck,
            domRemoteProxyHandlerFamily: *const ::std::os::raw::c_void,
        ) {
            todo!("SetDOMProxyInformation")
        }
        pub type GenericMicroTask = root::JS::Value;
        pub type JSMicroTask = root::JSObject;
        pub unsafe fn IsJSMicroTask(hv: *const root::JS::GenericMicroTask) -> bool {
            todo!("IsJSMicroTask")
        }
        pub unsafe fn ToMaybeWrappedJSMicroTask(
            genericMicroTask: *const root::JS::GenericMicroTask,
        ) -> *mut root::JS::JSMicroTask {
            todo!("ToMaybeWrappedJSMicroTask")
        }
        pub unsafe fn RunJSMicroTask(
            cx: *mut root::JSContext,
            entry: root::JS::Handle<*mut root::JS::JSMicroTask>,
        ) -> bool {
            todo!("RunJSMicroTask")
        }
        pub unsafe fn EnqueueMicroTask(
            cx: *mut root::JSContext,
            entry: *const root::JS::GenericMicroTask,
        ) -> bool {
            todo!("EnqueueMicroTask")
        }
        pub unsafe fn HasAnyMicroTasks(cx: *mut root::JSContext) -> bool {
            todo!("HasAnyMicroTasks")
        }
        pub unsafe fn GetExecutionGlobalFromJSMicroTask(
            entry: *mut root::JS::JSMicroTask,
        ) -> *mut root::JSObject {
            todo!("GetExecutionGlobalFromJSMicroTask")
        }
        pub unsafe fn MaybeGetHostDefinedDataFromJSMicroTask(
            entry: *mut root::JS::JSMicroTask,
            incumbentGlobal: root::JS::MutableHandleObject,
            optionalHostDefinedData: root::JS::MutableHandleObject,
        ) -> bool {
            todo!("MaybeGetHostDefinedDataFromJSMicroTask")
        }
        pub unsafe fn MaybeGetPromiseFromJSMicroTask(
            entry: *mut root::JS::JSMicroTask,
        ) -> *mut root::JSObject {
            todo!("MaybeGetPromiseFromJSMicroTask")
        }
        pub unsafe fn GetRealmPrincipals(
            realm: *mut root::JS::Realm,
        ) -> *mut root::JSPrincipals {
            todo!("GetRealmPrincipals")
        }
        pub unsafe fn SetRealmPrincipals(
            realm: *mut root::JS::Realm,
            principals: *mut root::JSPrincipals,
        ) {
            todo!("SetRealmPrincipals")
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct CallArgs {
            pub argv_: *mut root::JS::Value,
            pub argc_: ::std::os::raw::c_uint,
            pub _bitfield_align_1: [u8; 0],
            pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 1usize]>,
            pub __bindgen_padding_0: [u8; 3usize],
        }
        impl CallArgs {
            #[inline]
            pub fn constructing_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
            }
            #[inline]
            pub fn ignoresReturnValue_(&self) -> bool {
                unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
            }
            #[inline]
            pub fn new_bitfield_1(
                constructing_: bool,
                ignoresReturnValue_: bool,
            ) -> root::__BindgenBitfieldUnit<[u8; 1usize]> {
                let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<
                    [u8; 1usize],
                > = Default::default();
                __bindgen_bitfield_unit
                    .set(
                        0usize,
                        1u8,
                        {
                            let constructing_: u8 = unsafe {
                                ::std::mem::transmute(constructing_)
                            };
                            constructing_ as u64
                        },
                    );
                __bindgen_bitfield_unit
                    .set(
                        1usize,
                        1u8,
                        {
                            let ignoresReturnValue_: u8 = unsafe {
                                ::std::mem::transmute(ignoresReturnValue_)
                            };
                            ignoresReturnValue_ as u64
                        },
                    );
                __bindgen_bitfield_unit
            }
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct MutableHandleIdVector {
            pub ptr: *mut ::std::os::raw::c_void,
        }
        #[repr(C)]
        #[derive(Debug, Copy, Clone, PartialEq)]
        pub struct HandleObjectVector {
            pub ptr: *mut ::std::os::raw::c_void,
        }
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSAtom {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSContext {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSFunction {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSObject {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSRuntime {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSScript {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSString {
        _unused: [u8; 0],
    }
    pub type jsid = root::JS::PropertyKey;
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSLinearString {
        _unused: [u8; 0],
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSType {
        JSTYPE_UNDEFINED = 0,
        JSTYPE_OBJECT = 1,
        JSTYPE_FUNCTION = 2,
        JSTYPE_STRING = 3,
        JSTYPE_NUMBER = 4,
        JSTYPE_BOOLEAN = 5,
        JSTYPE_SYMBOL = 6,
        JSTYPE_BIGINT = 7,
        JSTYPE_LIMIT = 8,
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSProtoKey {
        JSProto_Null = 0,
        JSProto_Object = 1,
        JSProto_Function = 2,
        JSProto_BoundFunction = 3,
        JSProto_Array = 4,
        JSProto_Boolean = 5,
        JSProto_JSON = 6,
        JSProto_Date = 7,
        JSProto_Math = 8,
        JSProto_Number = 9,
        JSProto_String = 10,
        JSProto_RegExp = 11,
        JSProto_Error = 12,
        JSProto_InternalError = 13,
        JSProto_AggregateError = 14,
        JSProto_EvalError = 15,
        JSProto_RangeError = 16,
        JSProto_ReferenceError = 17,
        JSProto_SuppressedError = 18,
        JSProto_SyntaxError = 19,
        JSProto_TypeError = 20,
        JSProto_URIError = 21,
        JSProto_DebuggeeWouldRun = 22,
        JSProto_CompileError = 23,
        JSProto_LinkError = 24,
        JSProto_RuntimeError = 25,
        JSProto_SuspendError = 26,
        JSProto_ArrayBuffer = 27,
        JSProto_Int8Array = 28,
        JSProto_Uint8Array = 29,
        JSProto_Int16Array = 30,
        JSProto_Uint16Array = 31,
        JSProto_Int32Array = 32,
        JSProto_Uint32Array = 33,
        JSProto_Float32Array = 34,
        JSProto_Float64Array = 35,
        JSProto_Uint8ClampedArray = 36,
        JSProto_BigInt64Array = 37,
        JSProto_BigUint64Array = 38,
        JSProto_Float16Array = 39,
        JSProto_BigInt = 40,
        JSProto_Proxy = 41,
        JSProto_WeakMap = 42,
        JSProto_Map = 43,
        JSProto_Set = 44,
        JSProto_DataView = 45,
        JSProto_Symbol = 46,
        JSProto_SharedArrayBuffer = 47,
        JSProto_Intl = 48,
        JSProto_Collator = 49,
        JSProto_DateTimeFormat = 50,
        JSProto_DisplayNames = 51,
        JSProto_DurationFormat = 52,
        JSProto_ListFormat = 53,
        JSProto_Locale = 54,
        JSProto_NumberFormat = 55,
        JSProto_PluralRules = 56,
        JSProto_RelativeTimeFormat = 57,
        JSProto_Segmenter = 58,
        JSProto_Reflect = 59,
        JSProto_WeakSet = 60,
        JSProto_TypedArray = 61,
        JSProto_Atomics = 62,
        JSProto_SavedFrame = 63,
        JSProto_Promise = 64,
        JSProto_AsyncFunction = 65,
        JSProto_GeneratorFunction = 66,
        JSProto_AsyncGeneratorFunction = 67,
        JSProto_WebAssembly = 68,
        JSProto_WasmModule = 69,
        JSProto_WasmComponent = 70,
        JSProto_WasmInstance = 71,
        JSProto_WasmMemory = 72,
        JSProto_WasmTable = 73,
        JSProto_WasmGlobal = 74,
        JSProto_WasmTag = 75,
        JSProto_WasmFunction = 76,
        JSProto_WasmSuspending = 77,
        JSProto_WasmException = 78,
        JSProto_FinalizationRegistry = 79,
        JSProto_WeakRef = 80,
        JSProto_Iterator = 81,
        JSProto_AsyncIterator = 82,
        JSProto_AbstractModuleSource = 83,
        JSProto_DisposableStack = 84,
        JSProto_AsyncDisposableStack = 85,
        JSProto_Temporal = 86,
        JSProto_Duration = 87,
        JSProto_Instant = 88,
        JSProto_PlainDate = 89,
        JSProto_PlainDateTime = 90,
        JSProto_PlainMonthDay = 91,
        JSProto_PlainYearMonth = 92,
        JSProto_PlainTime = 93,
        JSProto_TemporalNow = 94,
        JSProto_ZonedDateTime = 95,
        JSProto_LIMIT = 96,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSStructuredCloneReader {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSStructuredCloneWriter {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct already_AddRefed<T> {
        pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
        pub mRawPtr: *mut T,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct nsISupports {
        _unused: [u8; 0],
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct RefPtr<T> {
        pub _phantom_0: ::std::marker::PhantomData<::std::cell::UnsafeCell<T>>,
        pub mRawPtr: *mut T,
    }
    #[repr(C)]
    pub struct JSTracer__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSTracer {
        pub vtable_: *const JSTracer__bindgen_vtable,
        pub runtime_: *mut root::JSRuntime,
        pub context_: root::JS::TracingContext,
        pub kind_: root::JS::TracerKind,
        pub options_: root::JS::TraceOptions,
    }
    pub type MozRefCountType = usize;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct Flow {
        pub mFlowId: u64,
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct ProfilingStack {
        pub capacity: u32,
        pub frames: u64,
        pub stackPointer: u32,
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct JSAutoRealm {
        pub cx_: *mut root::JSContext,
        pub oldRealm_: *mut root::JS::Realm,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSValueType {
        JSVAL_TYPE_DOUBLE = 0,
        JSVAL_TYPE_INT32 = 1,
        JSVAL_TYPE_BOOLEAN = 2,
        JSVAL_TYPE_UNDEFINED = 3,
        JSVAL_TYPE_NULL = 4,
        JSVAL_TYPE_MAGIC = 5,
        JSVAL_TYPE_STRING = 6,
        JSVAL_TYPE_SYMBOL = 7,
        JSVAL_TYPE_PRIVATE_GCTHING = 8,
        JSVAL_TYPE_BIGINT = 9,
        JSVAL_TYPE_OBJECT = 12,
        JSVAL_TYPE_UNKNOWN = 32,
    }
    pub type JSNative = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            argc: ::std::os::raw::c_uint,
            vp: *mut root::JS::Value,
        ) -> bool,
    >;
    pub unsafe fn JS_CallFunctionName(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        args: *const root::JS::HandleValueArray,
        rval: root::JS::MutableHandle<root::JS::Value>,
    ) -> bool {
        todo!("JS_CallFunctionName")
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone)]
    pub struct JSAtomState {
        _unused: [u8; 0],
    }
    pub type JSAddPropertyOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            v: root::JS::HandleValue,
        ) -> bool,
    >;
    pub type JSDeletePropertyOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            result: *mut root::JS::ObjectOpResult,
        ) -> bool,
    >;
    pub type JSNewEnumerateOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            properties: root::JS::MutableHandleIdVector,
            enumerableOnly: bool,
        ) -> bool,
    >;
    pub type JSEnumerateOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
        ) -> bool,
    >;
    pub type JSFunToStringOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            isToSource: bool,
        ) -> *mut root::JSString,
    >;
    pub type JSResolveOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            resolvedp: *mut bool,
        ) -> bool,
    >;
    pub type JSMayResolveOp = ::std::option::Option<
        unsafe extern "C" fn(
            names: *const root::JSAtomState,
            id: root::jsid,
            maybeObj: *mut root::JSObject,
        ) -> bool,
    >;
    pub type JSFinalizeOp = ::std::option::Option<
        unsafe extern "C" fn(gcx: *mut root::JS::GCContext, obj: *mut root::JSObject),
    >;
    pub type JSTraceOp = ::std::option::Option<
        unsafe extern "C" fn(trc: *mut root::JSTracer, obj: *mut root::JSObject),
    >;
    pub type JSObjectMovedOp = ::std::option::Option<
        unsafe extern "C" fn(obj: *mut root::JSObject, old: *mut root::JSObject) -> usize,
    >;
    pub const JSCLASS_DELAY_METADATA_BUILDER: u32 = 2;
    pub const JSCLASS_IS_DOMJSCLASS: u32 = 16;
    pub const JSCLASS_USERBIT1: u32 = 128;
    pub const JSCLASS_RESERVED_SLOTS_SHIFT: usize = 8;
    pub const JSCLASS_RESERVED_SLOTS_MASK: u32 = 255;
    pub const JSCLASS_HIGH_FLAGS_SHIFT: u32 = 16;
    pub const JSCLASS_IS_GLOBAL: u32 = 131072;
    pub const JSCLASS_IS_PROXY: u32 = 524288;
    pub const JSCLASS_FOREGROUND_FINALIZE: u32 = 16777216;
    pub const JSCLASS_GLOBAL_SLOT_COUNT: u32 = 6;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSClassOps {
        pub addProperty: root::JSAddPropertyOp,
        pub delProperty: root::JSDeletePropertyOp,
        pub enumerate: root::JSEnumerateOp,
        pub newEnumerate: root::JSNewEnumerateOp,
        pub resolve: root::JSResolveOp,
        pub mayResolve: root::JSMayResolveOp,
        pub finalize: root::JSFinalizeOp,
        pub call: root::JSNative,
        pub construct: root::JSNative,
        pub trace: root::JSTraceOp,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSClass {
        pub name: *const ::std::os::raw::c_char,
        pub flags: u32,
        pub cOps: *const root::JSClassOps,
        pub spec: *const root::js::ClassSpec,
        pub ext: *const root::js::ClassExtension,
        pub oOps: *const root::js::ObjectOps,
    }
    pub const JSClass_NON_NATIVE: u32 = 262144;
    pub unsafe fn JS_NewContext(
        maxbytes: u32,
        parentRuntime: *mut root::JSRuntime,
    ) -> *mut root::JSContext {
        todo!("JS_NewContext")
    }
    pub unsafe fn JS_DestroyContext(cx: *mut root::JSContext) {
        todo!("JS_DestroyContext")
    }
    pub unsafe fn JS_GetRuntime(cx: *mut root::JSContext) -> *mut root::JSRuntime {
        todo!("JS_GetRuntime")
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSGCParamKey {
        JSGC_MAX_BYTES = 0,
        JSGC_MAX_NURSERY_BYTES = 2,
        JSGC_BYTES = 3,
        JSGC_NUMBER = 4,
        JSGC_INCREMENTAL_GC_ENABLED = 5,
        JSGC_PER_ZONE_GC_ENABLED = 6,
        JSGC_UNUSED_CHUNKS = 7,
        JSGC_TOTAL_CHUNKS = 8,
        JSGC_SLICE_TIME_BUDGET_MS = 9,
        JSGC_HIGH_FREQUENCY_TIME_LIMIT = 11,
        JSGC_SMALL_HEAP_SIZE_MAX = 12,
        JSGC_LARGE_HEAP_SIZE_MIN = 13,
        JSGC_HIGH_FREQUENCY_SMALL_HEAP_GROWTH = 14,
        JSGC_HIGH_FREQUENCY_LARGE_HEAP_GROWTH = 15,
        JSGC_LOW_FREQUENCY_HEAP_GROWTH = 16,
        JSGC_BALANCED_HEAP_LIMITS_ENABLED = 17,
        JSGC_HEAP_GROWTH_FACTOR = 18,
        JSGC_ALLOCATION_THRESHOLD = 19,
        JSGC_MIN_EMPTY_CHUNK_COUNT = 21,
        JSGC_COMPACTING_ENABLED = 23,
        JSGC_PARALLEL_MARKING_ENABLED = 24,
        JSGC_SMALL_HEAP_INCREMENTAL_LIMIT = 25,
        JSGC_LARGE_HEAP_INCREMENTAL_LIMIT = 26,
        JSGC_NURSERY_EAGER_COLLECTION_THRESHOLD_KB = 27,
        JSGC_NURSERY_EAGER_COLLECTION_THRESHOLD_PERCENT = 30,
        JSGC_MIN_NURSERY_BYTES = 31,
        JSGC_MIN_LAST_DITCH_GC_PERIOD = 32,
        JSGC_ZONE_ALLOC_DELAY_KB = 33,
        JSGC_NURSERY_BYTES = 34,
        JSGC_MALLOC_THRESHOLD_BASE = 35,
        JSGC_INCREMENTAL_WEAKMAP_ENABLED = 37,
        JSGC_CHUNK_BYTES = 38,
        JSGC_HELPER_THREAD_RATIO = 39,
        JSGC_MAX_HELPER_THREADS = 40,
        JSGC_HELPER_THREAD_COUNT = 41,
        JSGC_MAJOR_GC_NUMBER = 44,
        JSGC_MINOR_GC_NUMBER = 45,
        JSGC_NURSERY_EAGER_COLLECTION_TIMEOUT_MS = 46,
        JSGC_SYSTEM_PAGE_SIZE_KB = 47,
        JSGC_URGENT_THRESHOLD_MB = 48,
        JSGC_MARKING_THREAD_COUNT = 49,
        JSGC_PARALLEL_MARKING_THRESHOLD_MB = 50,
        JSGC_SEMISPACE_NURSERY_ENABLED = 51,
        JSGC_MAX_MARKING_THREADS = 52,
        JSGC_GENERATE_MISSING_ALLOC_SITES = 53,
        JSGC_SLICE_NUMBER = 54,
        JSGC_NURSERY_ENABLED = 55,
        JSGC_HIGH_FREQUENCY_MODE = 56,
        JSGC_NURSERY_MAX_TIME_GOAL_MS = 57,
        JSGC_STORE_BUFFER_ENTRIES = 58,
        JSGC_STORE_BUFFER_SCALING = 59,
        JSGC_CONCURRENT_MARKING_ENABLED = 60,
    }
    pub type JSTraceDataOp = ::std::option::Option<
        unsafe extern "C" fn(trc: *mut root::JSTracer, data: *mut ::std::os::raw::c_void),
    >;
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSGCStatus {
        JSGC_BEGIN = 0,
        JSGC_END = 1,
    }
    #[repr(C)]
    pub struct JSExternalStringCallbacks__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSExternalStringCallbacks {
        pub vtable_: *const JSExternalStringCallbacks__bindgen_vtable,
    }
    pub type JSGCCallback = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            status: root::JSGCStatus,
            reason: root::JS::GCReason,
            data: *mut ::std::os::raw::c_void,
        ),
    >;
    pub unsafe fn JS_AddExtraGCRootsTracer(
        cx: *mut root::JSContext,
        traceOp: root::JSTraceDataOp,
        data: *mut ::std::os::raw::c_void,
    ) -> bool {
        todo!("JS_AddExtraGCRootsTracer")
    }
    pub unsafe fn JS_GC(cx: *mut root::JSContext, reason: root::JS::GCReason) {
        todo!("JS_GC")
    }
    pub unsafe fn JS_MaybeGC(cx: *mut root::JSContext) {
        todo!("JS_MaybeGC")
    }
    pub unsafe fn JS_SetGCCallback(
        cx: *mut root::JSContext,
        cb: root::JSGCCallback,
        data: *mut ::std::os::raw::c_void,
    ) {
        todo!("JS_SetGCCallback")
    }
    pub unsafe fn JS_SetGCParameter(
        cx: *mut root::JSContext,
        key: root::JSGCParamKey,
        value: u32,
    ) {
        todo!("JS_SetGCParameter")
    }
    pub unsafe fn JS_GetGCParameter(
        cx: *mut root::JSContext,
        key: root::JSGCParamKey,
    ) -> u32 {
        todo!("JS_GetGCParameter")
    }
    pub unsafe fn JS_DefineDebuggerObject(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
    ) -> bool {
        todo!("JS_DefineDebuggerObject")
    }
    pub unsafe fn JS_IsExceptionPending(cx: *mut root::JSContext) -> bool {
        todo!("JS_IsExceptionPending")
    }
    pub unsafe fn JS_GetPendingException(
        cx: *mut root::JSContext,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_GetPendingException")
    }
    pub unsafe fn JS_SetPendingException(
        cx: *mut root::JSContext,
        v: root::JS::HandleValue,
        behavior: root::JS::ExceptionStackBehavior,
    ) {
        todo!("JS_SetPendingException")
    }
    pub unsafe fn JS_ClearPendingException(cx: *mut root::JSContext) {
        todo!("JS_ClearPendingException")
    }
    pub unsafe fn JS_ErrorFromException(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        errorReport: *mut root::JS::BorrowedErrorReport,
    ) -> bool {
        todo!("JS_ErrorFromException")
    }
    impl root::JSExnType {
        pub const JSEXN_FIRST: root::JSExnType = JSExnType::JSEXN_ERR;
    }
    impl root::JSExnType {
        pub const JSEXN_WARN: root::JSExnType = JSExnType::JSEXN_ERROR_LIMIT;
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSExnType {
        JSEXN_ERR = 0,
        JSEXN_INTERNALERR = 1,
        JSEXN_AGGREGATEERR = 2,
        JSEXN_EVALERR = 3,
        JSEXN_RANGEERR = 4,
        JSEXN_REFERENCEERR = 5,
        JSEXN_SUPPRESSEDERR = 6,
        JSEXN_SYNTAXERR = 7,
        JSEXN_TYPEERR = 8,
        JSEXN_URIERR = 9,
        JSEXN_DEBUGGEEWOULDRUN = 10,
        JSEXN_WASMCOMPILEERROR = 11,
        JSEXN_WASMLINKERROR = 12,
        JSEXN_WASMRUNTIMEERROR = 13,
        JSEXN_WASMSUSPENDERROR = 14,
        JSEXN_ERROR_LIMIT = 15,
        JSEXN_NOTE = 16,
        JSEXN_LIMIT = 17,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSErrorFormatString {
        pub name: *const ::std::os::raw::c_char,
        pub format: *const ::std::os::raw::c_char,
        pub argCount: u16,
        pub exnType: i16,
    }
    pub type JSErrorCallback = ::std::option::Option<
        unsafe extern "C" fn(
            userRef: *mut ::std::os::raw::c_void,
            errorNumber: ::std::os::raw::c_uint,
        ) -> *const root::JSErrorFormatString,
    >;
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct JSErrorBase {
        pub message_: root::JS::ConstUTF8CharsZ,
        pub filename: root::JS::ConstUTF8CharsZ,
        pub sourceId: ::std::os::raw::c_uint,
        pub lineno: u32,
        pub column: root::JS::ColumnNumberOneOrigin,
        pub errorNumber: ::std::os::raw::c_uint,
        pub errorMessageName: *const ::std::os::raw::c_char,
        pub _bitfield_align_1: [u8; 0],
        pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 1usize]>,
        pub __bindgen_padding_0: [u8; 7usize],
    }
    impl JSErrorBase {
        #[inline]
        pub fn ownsMessage_(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
        }
        #[inline]
        pub fn new_bitfield_1(
            ownsMessage_: bool,
        ) -> root::__BindgenBitfieldUnit<[u8; 1usize]> {
            let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<[u8; 1usize]> = Default::default();
            __bindgen_bitfield_unit
                .set(
                    0usize,
                    1u8,
                    {
                        let ownsMessage_: u8 = unsafe {
                            ::std::mem::transmute(ownsMessage_)
                        };
                        ownsMessage_ as u64
                    },
                );
            __bindgen_bitfield_unit
        }
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct JSErrorReport {
        pub _base: root::JSErrorBase,
        pub linebuf_: *const u16,
        pub linebufLength_: usize,
        pub tokenOffset_: usize,
        pub notes: u64,
        pub exnType: i16,
        pub _bitfield_align_1: [u8; 0],
        pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 1usize]>,
        pub __bindgen_padding_0: [u8; 5usize],
    }
    impl JSErrorReport {
        #[inline]
        pub fn isMuted(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
        }
        #[inline]
        pub fn isWarning_(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
        }
        #[inline]
        pub fn ownsLinebuf_(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(2usize, 1u8) as u8) }
        }
        #[inline]
        pub fn new_bitfield_1(
            isMuted: bool,
            isWarning_: bool,
            ownsLinebuf_: bool,
        ) -> root::__BindgenBitfieldUnit<[u8; 1usize]> {
            let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<[u8; 1usize]> = Default::default();
            __bindgen_bitfield_unit
                .set(
                    0usize,
                    1u8,
                    {
                        let isMuted: u8 = unsafe { ::std::mem::transmute(isMuted) };
                        isMuted as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    1usize,
                    1u8,
                    {
                        let isWarning_: u8 = unsafe {
                            ::std::mem::transmute(isWarning_)
                        };
                        isWarning_ as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    2usize,
                    1u8,
                    {
                        let ownsLinebuf_: u8 = unsafe {
                            ::std::mem::transmute(ownsLinebuf_)
                        };
                        ownsLinebuf_ as u64
                    },
                );
            __bindgen_bitfield_unit
        }
    }
    pub unsafe fn JS_ReportErrorNumberUTF8(
        cx: *mut root::JSContext,
        errorCallback: root::JSErrorCallback,
        userRef: *mut ::std::os::raw::c_void,
        errorNumber: ::std::os::raw::c_uint,
        // Variadic in C++. Satellite only ever passes the message.
        message: *const ::std::os::raw::c_char,
    ) {
        todo!("JS_ReportErrorNumberUTF8")
    }
    pub unsafe fn JS_IsGlobalObject(obj: *mut root::JSObject) -> bool {
        todo!("JS_IsGlobalObject")
    }
    pub unsafe fn JS_NewGlobalObject(
        cx: *mut root::JSContext,
        clasp: *const root::JSClass,
        principals: *mut root::JSPrincipals,
        hookOption: root::JS::OnNewGlobalHookOption,
        options: *const root::JS::RealmOptions,
    ) -> *mut root::JSObject {
        todo!("JS_NewGlobalObject")
    }
    pub unsafe extern "C" fn JS_GlobalObjectTraceHook(
        trc: *mut root::JSTracer,
        global: *mut root::JSObject,
    ) {
        todo!("JS_GlobalObjectTraceHook")
    }
    pub unsafe fn JS_FireOnNewGlobalObject(
        cx: *mut root::JSContext,
        global: root::JS::HandleObject,
    ) {
        todo!("JS_FireOnNewGlobalObject")
    }
    pub type JSInterruptCallback = ::std::option::Option<
        unsafe extern "C" fn(arg1: *mut root::JSContext) -> bool,
    >;
    pub unsafe fn JS_AddInterruptCallback(
        cx: *mut root::JSContext,
        callback: root::JSInterruptCallback,
    ) -> bool {
        todo!("JS_AddInterruptCallback")
    }
    pub unsafe fn JS_RequestInterruptCallback(cx: *mut root::JSContext) {
        todo!("JS_RequestInterruptCallback")
    }
    pub unsafe fn JS_RequestInterruptCallbackCanWait(cx: *mut root::JSContext) {
        todo!("JS_RequestInterruptCallbackCanWait")
    }
    pub unsafe fn JS_malloc(
        cx: *mut root::JSContext,
        nbytes: usize,
    ) -> *mut ::std::os::raw::c_void {
        todo!("JS_malloc")
    }
    #[repr(C)]
    pub struct JSPrincipals__bindgen_vtable(::std::os::raw::c_void);
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSPrincipals {
        pub vtable_: *const JSPrincipals__bindgen_vtable,
        pub refcount: u32,
    }
    pub unsafe fn JS_HoldPrincipals(principals: *mut root::JSPrincipals) {
        todo!("JS_HoldPrincipals")
    }
    pub unsafe fn JS_DropPrincipals(
        cx: *mut root::JSContext,
        principals: *mut root::JSPrincipals,
    ) {
        todo!("JS_DropPrincipals")
    }
    pub type JSSubsumesOp = ::std::option::Option<
        unsafe extern "C" fn(
            first: *mut root::JSPrincipals,
            second: *mut root::JSPrincipals,
        ) -> bool,
    >;
    pub type JSCSPEvalChecker = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            kind: root::JS::RuntimeCode,
            codeString: root::JS::Handle<*mut root::JSString>,
            compilationType: root::JS::CompilationType,
            parameterStrings: root::JS::Handle<
                root::JS::StackGCVector<*mut root::JSString, root::js::TempAllocPolicy>,
            >,
            bodyString: root::JS::Handle<*mut root::JSString>,
            parameterArgs: root::JS::Handle<
                root::JS::StackGCVector<root::JS::Value, root::js::TempAllocPolicy>,
            >,
            bodyArg: root::JS::Handle<root::JS::Value>,
            outCanCompileStrings: *mut bool,
        ) -> bool,
    >;
    pub type JSCodeForEvalOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            code: root::JS::HandleObject,
            outCode: root::JS::MutableHandle<*mut root::JSString>,
        ) -> bool,
    >;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSSecurityCallbacks {
        pub contentSecurityPolicyAllows: root::JSCSPEvalChecker,
        pub codeForEvalGets: root::JSCodeForEvalOp,
        pub subsumes: root::JSSubsumesOp,
    }
    pub unsafe fn JS_SetSecurityCallbacks(
        cx: *mut root::JSContext,
        callbacks: *const root::JSSecurityCallbacks,
    ) {
        todo!("JS_SetSecurityCallbacks")
    }
    pub unsafe fn JS_SetTrustedPrincipals(
        cx: *mut root::JSContext,
        prin: *mut root::JSPrincipals,
    ) {
        todo!("JS_SetTrustedPrincipals")
    }
    pub type JSDestroyPrincipalsOp = ::std::option::Option<
        unsafe extern "C" fn(principals: *mut root::JSPrincipals),
    >;
    pub unsafe fn JS_InitDestroyPrincipalsCallback(
        cx: *mut root::JSContext,
        destroyPrincipals: root::JSDestroyPrincipalsOp,
    ) {
        todo!("JS_InitDestroyPrincipalsCallback")
    }
    pub type JSReadPrincipalsOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            reader: *mut root::JSStructuredCloneReader,
            outPrincipals: *mut *mut root::JSPrincipals,
        ) -> bool,
    >;
    pub unsafe fn JS_InitReadPrincipalsCallback(
        cx: *mut root::JSContext,
        read: root::JSReadPrincipalsOp,
    ) {
        todo!("JS_InitReadPrincipalsCallback")
    }
    pub unsafe fn JS_DefinePropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        desc: root::JS::Handle<root::JS::PropertyDescriptor>,
        result: *mut root::JS::ObjectOpResult,
    ) -> bool {
        todo!("JS_DefinePropertyById")
    }
    pub unsafe fn JS_DefinePropertyById2(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        value: root::JS::Handle<root::JS::Value>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefinePropertyById2")
    }
    pub unsafe fn JS_DefinePropertyById5(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        value: root::JS::Handle<*mut root::JSObject>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefinePropertyById5")
    }
    pub unsafe fn JS_DefineProperty(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        value: root::JS::Handle<root::JS::Value>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineProperty")
    }
    pub unsafe fn JS_DefineProperty3(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        value: root::JS::Handle<*mut root::JSObject>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineProperty3")
    }
    pub unsafe fn JS_DefineProperty4(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        value: root::JS::Handle<*mut root::JSString>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineProperty4")
    }
    pub unsafe fn JS_DefineProperty5(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        value: i32,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineProperty5")
    }
    pub unsafe fn JS_DefineUCProperty2(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const u16,
        namelen: usize,
        value: root::JS::Handle<root::JS::Value>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineUCProperty2")
    }
    pub unsafe fn JS_DefineElement(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        index: u32,
        value: root::JS::Handle<root::JS::Value>,
        attrs: ::std::os::raw::c_uint,
    ) -> bool {
        todo!("JS_DefineElement")
    }
    pub unsafe fn JS_HasPropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        foundp: *mut bool,
    ) -> bool {
        todo!("JS_HasPropertyById")
    }
    pub unsafe fn JS_HasProperty(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        foundp: *mut bool,
    ) -> bool {
        todo!("JS_HasProperty")
    }
    pub unsafe fn JS_HasOwnPropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        foundp: *mut bool,
    ) -> bool {
        todo!("JS_HasOwnPropertyById")
    }
    pub unsafe fn JS_HasOwnProperty(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        foundp: *mut bool,
    ) -> bool {
        todo!("JS_HasOwnProperty")
    }
    pub unsafe fn JS_ForwardGetPropertyTo(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        receiver: root::JS::Handle<root::JS::Value>,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_ForwardGetPropertyTo")
    }
    pub unsafe fn JS_GetPropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_GetPropertyById")
    }
    pub unsafe fn JS_GetProperty(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_GetProperty")
    }
    pub unsafe fn JS_GetElement(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        index: u32,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_GetElement")
    }
    pub unsafe fn JS_ForwardSetPropertyTo(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        v: root::JS::Handle<root::JS::Value>,
        receiver: root::JS::Handle<root::JS::Value>,
        result: *mut root::JS::ObjectOpResult,
    ) -> bool {
        todo!("JS_ForwardSetPropertyTo")
    }
    pub unsafe fn JS_SetProperty(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        name: *const ::std::os::raw::c_char,
        v: root::JS::Handle<root::JS::Value>,
    ) -> bool {
        todo!("JS_SetProperty")
    }
    pub unsafe fn JS_SetElement(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        index: u32,
        v: root::JS::Handle<root::JS::Value>,
    ) -> bool {
        todo!("JS_SetElement")
    }
    pub unsafe fn JS_DeletePropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        result: *mut root::JS::ObjectOpResult,
    ) -> bool {
        todo!("JS_DeletePropertyById")
    }
    pub unsafe fn JS_DefineProperties(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        ps: *const root::JSPropertySpec,
    ) -> bool {
        todo!("JS_DefineProperties")
    }
    pub unsafe fn JS_AlreadyHasOwnPropertyById(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        id: root::JS::Handle<root::jsid>,
        foundp: *mut bool,
    ) -> bool {
        todo!("JS_AlreadyHasOwnPropertyById")
    }
    pub unsafe fn JS_DefineFunctions(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        fs: *const root::JSFunctionSpec,
    ) -> bool {
        todo!("JS_DefineFunctions")
    }
    pub const JSPROP_ENUMERATE: u8 = 1;
    pub const JSPROP_READONLY: u8 = 2;
    pub const JSPROP_PERMANENT: u8 = 4;
    pub const JSPROP_RESOLVING: ::std::os::raw::c_uint = 8;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSNativeWrapper {
        pub op: root::JSNative,
        pub info: *const root::JSJitInfo,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSPropertySpec {
        pub name: root::JSPropertySpec_Name,
        pub attributes_: u8,
        pub kind_: root::JSPropertySpec_Kind,
        pub u: root::JSPropertySpec_AccessorsOrValue,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSPropertySpec_SelfHostedWrapper {
        pub unused: root::JSNative,
        pub funname: *const ::std::os::raw::c_char,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSPropertySpec_ValueWrapper {
        pub type_: root::JSPropertySpec_ValueWrapper_Type,
        pub __bindgen_anon_1: root::JSPropertySpec_ValueWrapper__bindgen_ty_1,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSPropertySpec_ValueWrapper_Type {
        String = 0,
        Int32 = 1,
        Double = 2,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSPropertySpec_ValueWrapper__bindgen_ty_1 {
        pub string: *const ::std::os::raw::c_char,
        pub int32: i32,
        pub double_: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSPropertySpec_Accessor {
        pub native: root::JSNativeWrapper,
        pub selfHosted: root::JSPropertySpec_SelfHostedWrapper,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSPropertySpec_AccessorsOrValue {
        pub accessors: root::JSPropertySpec_AccessorsOrValue_Accessors,
        pub value: root::JSPropertySpec_ValueWrapper,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSPropertySpec_AccessorsOrValue_Accessors {
        pub getter: root::JSPropertySpec_Accessor,
        pub setter: root::JSPropertySpec_Accessor,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSPropertySpec_Name {
        pub string_: *const ::std::os::raw::c_char,
        pub symbol_: usize,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSPropertySpec_Kind {
        Value = 0,
        SelfHostedAccessor = 1,
        NativeAccessor = 2,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSFunctionSpec {
        pub name: root::JSFunctionSpec_Name,
        pub call: root::JSNativeWrapper,
        pub nargs: u16,
        pub flags: u16,
        pub selfHostedName: *const ::std::os::raw::c_char,
    }
    pub type JSFunctionSpec_Name = root::JSPropertySpec_Name;
    pub type JSIterateCompartmentCallback = ::std::option::Option<
        unsafe extern "C" fn(
            arg1: *mut root::JSContext,
            arg2: *mut ::std::os::raw::c_void,
            arg3: *mut root::JS::Compartment,
        ) -> root::JS::CompartmentIterResult,
    >;
    pub unsafe fn JS_IterateCompartments(
        cx: *mut root::JSContext,
        data: *mut ::std::os::raw::c_void,
        compartmentCallback: root::JSIterateCompartmentCallback,
    ) {
        todo!("JS_IterateCompartments")
    }
    pub unsafe fn JS_SetNativeStackQuota(
        cx: *mut root::JSContext,
        systemCodeStackSize: root::JS::NativeStackSize,
        trustedScriptStackSize: root::JS::NativeStackSize,
        untrustedScriptStackSize: root::JS::NativeStackSize,
    ) {
        todo!("JS_SetNativeStackQuota")
    }
    pub unsafe fn JS_NewStringCopyN(
        cx: *mut root::JSContext,
        s: *const ::std::os::raw::c_char,
        n: usize,
    ) -> *mut root::JSString {
        todo!("JS_NewStringCopyN")
    }
    pub unsafe fn JS_NewStringCopyUTF8N(
        cx: *mut root::JSContext,
        s: *const root::JS::UTF8Chars,
    ) -> *mut root::JSString {
        todo!("JS_NewStringCopyUTF8N")
    }
    pub unsafe fn JS_AtomizeStringN(
        cx: *mut root::JSContext,
        s: *const ::std::os::raw::c_char,
        length: usize,
    ) -> *mut root::JSString {
        todo!("JS_AtomizeStringN")
    }
    pub unsafe fn JS_AtomizeUCStringN(
        cx: *mut root::JSContext,
        s: *const u16,
        length: usize,
    ) -> *mut root::JSString {
        todo!("JS_AtomizeUCStringN")
    }
    pub unsafe fn JS_AtomizeAndPinString(
        cx: *mut root::JSContext,
        s: *const ::std::os::raw::c_char,
    ) -> *mut root::JSString {
        todo!("JS_AtomizeAndPinString")
    }
    pub unsafe fn JS_GetStringLength(str_: *mut root::JSString) -> usize {
        todo!("JS_GetStringLength")
    }
    pub unsafe fn JS_GetLatin1StringCharsAndLength(
        cx: *mut root::JSContext,
        nogc: *const root::JS::AutoRequireNoGC,
        str_: *mut root::JSString,
        length: *mut usize,
    ) -> *const root::JS::Latin1Char {
        todo!("JS_GetLatin1StringCharsAndLength")
    }
    pub unsafe fn JS_GetTwoByteStringCharsAndLength(
        cx: *mut root::JSContext,
        nogc: *const root::JS::AutoRequireNoGC,
        str_: *mut root::JSString,
        length: *mut usize,
    ) -> *const u16 {
        todo!("JS_GetTwoByteStringCharsAndLength")
    }
    pub unsafe fn JS_DeprecatedStringHasLatin1Chars(str_: *mut root::JSString) -> bool {
        todo!("JS_DeprecatedStringHasLatin1Chars")
    }
    pub unsafe fn JS_ValueToFunction(
        cx: *mut root::JSContext,
        v: root::JS::HandleValue,
    ) -> *mut root::JSFunction {
        todo!("JS_ValueToFunction")
    }
    pub unsafe fn JS_ValueToSource(
        cx: *mut root::JSContext,
        v: root::JS::Handle<root::JS::Value>,
    ) -> *mut root::JSString {
        todo!("JS_ValueToSource")
    }
    pub unsafe fn JS_TypeOfValue(
        cx: *mut root::JSContext,
        v: root::JS::Handle<root::JS::Value>,
    ) -> root::JSType {
        todo!("JS_TypeOfValue")
    }
    pub unsafe fn JS_WrapObject(
        cx: *mut root::JSContext,
        objp: root::JS::MutableHandleObject,
    ) -> bool {
        todo!("JS_WrapObject")
    }
    pub unsafe fn JS_WrapValue(
        cx: *mut root::JSContext,
        vp: root::JS::MutableHandleValue,
    ) -> bool {
        todo!("JS_WrapValue")
    }
    pub unsafe fn JS_TransplantObject(
        cx: *mut root::JSContext,
        origobj: root::JS::HandleObject,
        target: root::JS::HandleObject,
    ) -> *mut root::JSObject {
        todo!("JS_TransplantObject")
    }
    pub unsafe extern "C" fn JS_ResolveStandardClass(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        id: root::JS::HandleId,
        resolved: *mut bool,
    ) -> bool {
        todo!("JS_ResolveStandardClass")
    }
    pub unsafe extern "C" fn JS_MayResolveStandardClass(
        names: *const root::JSAtomState,
        id: root::jsid,
        maybeObj: *mut root::JSObject,
    ) -> bool {
        todo!("JS_MayResolveStandardClass")
    }
    pub unsafe extern "C" fn JS_EnumerateStandardClasses(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
    ) -> bool {
        todo!("JS_EnumerateStandardClasses")
    }
    pub unsafe fn JS_NewEnumerateStandardClasses(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        properties: root::JS::MutableHandleIdVector,
        enumerableOnly: bool,
    ) -> bool {
        todo!("JS_NewEnumerateStandardClasses")
    }
    pub unsafe fn JS_StringToId(
        cx: *mut root::JSContext,
        s: root::JS::HandleString,
        idp: root::JS::MutableHandleId,
    ) -> bool {
        todo!("JS_StringToId")
    }
    pub unsafe fn JS_IdToValue(
        cx: *mut root::JSContext,
        id: root::jsid,
        vp: root::JS::MutableHandle<root::JS::Value>,
    ) -> bool {
        todo!("JS_IdToValue")
    }
    pub unsafe fn JS_LinkConstructorAndPrototype(
        cx: *mut root::JSContext,
        ctor: root::JS::Handle<*mut root::JSObject>,
        proto: root::JS::Handle<*mut root::JSObject>,
    ) -> bool {
        todo!("JS_LinkConstructorAndPrototype")
    }
    pub unsafe fn JS_NewObject(
        cx: *mut root::JSContext,
        clasp: *const root::JSClass,
    ) -> *mut root::JSObject {
        todo!("JS_NewObject")
    }
    pub unsafe fn JS_NewObjectWithGivenProto(
        cx: *mut root::JSContext,
        clasp: *const root::JSClass,
        proto: root::JS::Handle<*mut root::JSObject>,
    ) -> *mut root::JSObject {
        todo!("JS_NewObjectWithGivenProto")
    }
    pub unsafe fn JS_NewPlainObject(cx: *mut root::JSContext) -> *mut root::JSObject {
        todo!("JS_NewPlainObject")
    }
    pub unsafe fn JS_FreezeObject(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
    ) -> bool {
        todo!("JS_FreezeObject")
    }
    pub unsafe fn JS_GetPrototype(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        result: root::JS::MutableHandleObject,
    ) -> bool {
        todo!("JS_GetPrototype")
    }
    pub unsafe fn JS_SetPrototype(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        proto: root::JS::HandleObject,
    ) -> bool {
        todo!("JS_SetPrototype")
    }
    pub unsafe fn JS_SetImmutablePrototype(
        cx: *mut root::JSContext,
        obj: root::JS::HandleObject,
        succeeded: *mut bool,
    ) -> bool {
        todo!("JS_SetImmutablePrototype")
    }
    pub unsafe fn JS_SetReservedSlot(
        obj: *mut root::JSObject,
        index: u32,
        v: *const root::JS::Value,
    ) {
        todo!("JS_SetReservedSlot")
    }
    pub const JSFUN_CONSTRUCTOR: ::std::os::raw::c_uint = 1024;
    pub unsafe fn JS_NewFunction(
        cx: *mut root::JSContext,
        call: root::JSNative,
        nargs: ::std::os::raw::c_uint,
        flags: ::std::os::raw::c_uint,
        name: *const ::std::os::raw::c_char,
    ) -> *mut root::JSFunction {
        todo!("JS_NewFunction")
    }
    pub unsafe fn JS_GetFunctionObject(
        fun: *mut root::JSFunction,
    ) -> *mut root::JSObject {
        todo!("JS_GetFunctionObject")
    }
    pub unsafe fn JS_GetFunctionId(
        cx: *mut root::JSContext,
        fun: root::JS::Handle<*mut root::JSFunction>,
        name: root::JS::MutableHandle<*mut root::JSString>,
    ) -> bool {
        todo!("JS_GetFunctionId")
    }
    pub unsafe fn JS_GetFunctionDisplayId(
        cx: *mut root::JSContext,
        fun: root::JS::Handle<*mut root::JSFunction>,
        name: root::JS::MutableHandle<*mut root::JSString>,
    ) -> bool {
        todo!("JS_GetFunctionDisplayId")
    }
    pub unsafe fn JS_GetFunctionArity(fun: *mut root::JSFunction) -> u16 {
        todo!("JS_GetFunctionArity")
    }
    pub unsafe fn JS_GetGlobalFromScript(
        script: *mut root::JSScript,
    ) -> *mut root::JSObject {
        todo!("JS_GetGlobalFromScript")
    }
    pub unsafe fn JS_SetOffthreadIonCompilationEnabled(
        cx: *mut root::JSContext,
        enabled: bool,
    ) {
        todo!("JS_SetOffthreadIonCompilationEnabled")
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSJitCompilerOption {
        JSJITCOMPILER_BASELINE_INTERPRETER_WARMUP_TRIGGER = 0,
        JSJITCOMPILER_BASELINE_WARMUP_TRIGGER = 1,
        JSJITCOMPILER_IC_FORCE_MEGAMORPHIC = 2,
        JSJITCOMPILER_ION_NORMAL_WARMUP_TRIGGER = 3,
        JSJITCOMPILER_ION_GVN_ENABLE = 4,
        JSJITCOMPILER_ION_FORCE_IC = 5,
        JSJITCOMPILER_ION_ENABLE = 6,
        JSJITCOMPILER_JIT_TRUSTEDPRINCIPALS_ENABLE = 7,
        JSJITCOMPILER_ION_CHECK_RANGE_ANALYSIS = 8,
        JSJITCOMPILER_ION_FREQUENT_BAILOUT_THRESHOLD = 9,
        JSJITCOMPILER_BASE_REG_FOR_LOCALS = 10,
        JSJITCOMPILER_INLINING_BYTECODE_MAX_LENGTH = 11,
        JSJITCOMPILER_BASELINE_INTERPRETER_ENABLE = 12,
        JSJITCOMPILER_BASELINE_ENABLE = 13,
        JSJITCOMPILER_PORTABLE_BASELINE_ENABLE = 14,
        JSJITCOMPILER_PORTABLE_BASELINE_WARMUP_THRESHOLD = 15,
        JSJITCOMPILER_OFFTHREAD_COMPILATION_ENABLE = 16,
        JSJITCOMPILER_FULL_DEBUG_CHECKS = 17,
        JSJITCOMPILER_JUMP_THRESHOLD = 18,
        JSJITCOMPILER_NATIVE_REGEXP_ENABLE = 19,
        JSJITCOMPILER_JIT_HINTS_ENABLE = 20,
        JSJITCOMPILER_SIMULATOR_ALWAYS_INTERRUPT = 21,
        JSJITCOMPILER_SPECTRE_INDEX_MASKING = 22,
        JSJITCOMPILER_SPECTRE_OBJECT_MITIGATIONS = 23,
        JSJITCOMPILER_SPECTRE_STRING_MITIGATIONS = 24,
        JSJITCOMPILER_SPECTRE_VALUE_MASKING = 25,
        JSJITCOMPILER_SPECTRE_JIT_TO_CXX_CALLS = 26,
        JSJITCOMPILER_WRITE_PROTECT_CODE = 27,
        JSJITCOMPILER_WASM_FOLD_OFFSETS = 28,
        JSJITCOMPILER_WASM_DELAY_TIER2 = 29,
        JSJITCOMPILER_WASM_JIT_BASELINE = 30,
        JSJITCOMPILER_WASM_JIT_OPTIMIZING = 31,
        JSJITCOMPILER_REGEXP_DUPLICATE_NAMED_GROUPS = 32,
        JSJITCOMPILER_REGEXP_MODIFIERS = 33,
        JSJITCOMPILER_NOT_AN_OPTION = 34,
    }
    pub unsafe fn JS_SetGlobalJitCompilerOption(
        cx: *mut root::JSContext,
        opt: root::JSJitCompilerOption,
        value: u32,
    ) {
        todo!("JS_SetGlobalJitCompilerOption")
    }
    pub unsafe fn JS_IndexToId(
        cx: *mut root::JSContext,
        index: u32,
        arg1: root::JS::MutableHandleId,
    ) -> bool {
        todo!("JS_IndexToId")
    }
    pub unsafe fn JS_IsIdentifier(
        cx: *mut root::JSContext,
        str_: root::JS::HandleString,
        isIdentifier: *mut bool,
    ) -> bool {
        todo!("JS_IsIdentifier")
    }
    pub unsafe fn JS_ExecuteScript(
        cx: *mut root::JSContext,
        script: root::JS::Handle<*mut root::JSScript>,
        rval: root::JS::MutableHandle<root::JS::Value>,
    ) -> bool {
        todo!("JS_ExecuteScript")
    }
    pub unsafe fn JS_ShutDown() {
        todo!("JS_ShutDown")
    }
    pub type JSONWriteCallback = ::std::option::Option<
        unsafe extern "C" fn(
            buf: *const u16,
            len: u32,
            data: *mut ::std::os::raw::c_void,
        ) -> bool,
    >;
    pub unsafe fn JS_Stringify(
        cx: *mut root::JSContext,
        value: root::JS::MutableHandle<root::JS::Value>,
        replacer: root::JS::Handle<*mut root::JSObject>,
        space: root::JS::Handle<root::JS::Value>,
        callback: root::JSONWriteCallback,
        data: *mut ::std::os::raw::c_void,
    ) -> bool {
        todo!("JS_Stringify")
    }
    pub unsafe fn JS_ParseJSON(
        cx: *mut root::JSContext,
        chars: *const u16,
        len: u32,
        vp: root::JS::MutableHandle<root::JS::Value>,
    ) -> bool {
        todo!("JS_ParseJSON")
    }
    pub type ReadStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            r: *mut root::JSStructuredCloneReader,
            cloneDataPolicy: *const root::JS::CloneDataPolicy,
            tag: u32,
            data: u32,
            closure: *mut ::std::os::raw::c_void,
        ) -> *mut root::JSObject,
    >;
    pub type WriteStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            w: *mut root::JSStructuredCloneWriter,
            obj: root::JS::HandleObject,
            sameProcessScopeRequired: *mut bool,
            closure: *mut ::std::os::raw::c_void,
        ) -> bool,
    >;
    pub type StructuredCloneErrorOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            errorid: u32,
            closure: *mut ::std::os::raw::c_void,
            errorMessage: *const ::std::os::raw::c_char,
        ),
    >;
    pub type ReadTransferStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            r: *mut root::JSStructuredCloneReader,
            aCloneDataPolicy: *const root::JS::CloneDataPolicy,
            tag: u32,
            content: *mut ::std::os::raw::c_void,
            extraData: u64,
            closure: *mut ::std::os::raw::c_void,
            returnObject: root::JS::MutableHandleObject,
        ) -> bool,
    >;
    pub type TransferStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            closure: *mut ::std::os::raw::c_void,
            tag: *mut u32,
            ownership: *mut root::JS::TransferableOwnership,
            content: *mut *mut ::std::os::raw::c_void,
            extraData: *mut u64,
        ) -> bool,
    >;
    pub type FreeTransferStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            tag: u32,
            ownership: root::JS::TransferableOwnership,
            content: *mut ::std::os::raw::c_void,
            extraData: u64,
            closure: *mut ::std::os::raw::c_void,
        ),
    >;
    pub type CanTransferStructuredCloneOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            obj: root::JS::Handle<*mut root::JSObject>,
            sameProcessScopeRequired: *mut bool,
            closure: *mut ::std::os::raw::c_void,
        ) -> bool,
    >;
    pub type SharedArrayBufferClonedOp = ::std::option::Option<
        unsafe extern "C" fn(
            cx: *mut root::JSContext,
            receiving: bool,
            closure: *mut ::std::os::raw::c_void,
        ) -> bool,
    >;
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSStructuredCloneCallbacks {
        pub read: root::ReadStructuredCloneOp,
        pub write: root::WriteStructuredCloneOp,
        pub reportError: root::StructuredCloneErrorOp,
        pub readTransfer: root::ReadTransferStructuredCloneOp,
        pub writeTransfer: root::TransferStructuredCloneOp,
        pub freeTransfer: root::FreeTransferStructuredCloneOp,
        pub canTransfer: root::CanTransferStructuredCloneOp,
        pub sabCloned: root::SharedArrayBufferClonedOp,
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum OwnTransferablePolicy {
        OwnsTransferablesIfAny = 0,
        IgnoreTransferablesIfAny = 1,
        NoTransferables = 2,
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct JSStructuredCloneData {
        pub bufList_: root::JSStructuredCloneData_BufferList,
        pub scope_: root::JS::StructuredCloneScope,
        pub callbacks_: *const root::JSStructuredCloneCallbacks,
        pub closure_: *mut ::std::os::raw::c_void,
        pub ownTransferables_: root::OwnTransferablePolicy,
        pub refsHeld_: root::js::SharedArrayRawBufferRefs,
        pub stringBufferRefsHeld_: root::JSStructuredCloneData_StringBuffers,
    }
    pub type JSStructuredCloneData_BufferList = root::__BindgenOpaqueArray<u64, 9usize>;
    pub type JSStructuredCloneData_StringBuffers = root::__BindgenOpaqueArray<
        u64,
        7usize,
    >;
    pub unsafe fn JS_ReadStructuredClone(
        cx: *mut root::JSContext,
        data: *const root::JSStructuredCloneData,
        version: u32,
        scope: root::JS::StructuredCloneScope,
        vp: root::JS::MutableHandleValue,
        cloneDataPolicy: *const root::JS::CloneDataPolicy,
        optionalCallbacks: *const root::JSStructuredCloneCallbacks,
        closure: *mut ::std::os::raw::c_void,
    ) -> bool {
        todo!("JS_ReadStructuredClone")
    }
    pub unsafe fn JS_WriteStructuredClone(
        cx: *mut root::JSContext,
        v: root::JS::HandleValue,
        data: *mut root::JSStructuredCloneData,
        scope: root::JS::StructuredCloneScope,
        cloneDataPolicy: *const root::JS::CloneDataPolicy,
        optionalCallbacks: *const root::JSStructuredCloneCallbacks,
        closure: *mut ::std::os::raw::c_void,
        transferable: root::JS::HandleValue,
    ) -> bool {
        todo!("JS_WriteStructuredClone")
    }
    #[repr(C)]
    #[derive(Debug, PartialEq)]
    pub struct JSAutoStructuredCloneBuffer {
        pub data_: root::JSStructuredCloneData,
        pub version_: u32,
    }
    pub unsafe fn JS_ReadUint32Pair(
        r: *mut root::JSStructuredCloneReader,
        p1: *mut u32,
        p2: *mut u32,
    ) -> bool {
        todo!("JS_ReadUint32Pair")
    }
    pub unsafe fn JS_ReadBytes(
        r: *mut root::JSStructuredCloneReader,
        p: *mut ::std::os::raw::c_void,
        len: usize,
    ) -> bool {
        todo!("JS_ReadBytes")
    }
    pub unsafe fn JS_WriteUint32PairUnchecked(
        w: *mut root::JSStructuredCloneWriter,
        tag: u32,
        data: u32,
    ) -> bool {
        todo!("JS_WriteUint32PairUnchecked")
    }
    pub unsafe fn JS_WriteBytes(
        w: *mut root::JSStructuredCloneWriter,
        p: *const ::std::os::raw::c_void,
        len: usize,
    ) -> bool {
        todo!("JS_WriteBytes")
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSJitGetterCallArgs {
        pub _base: root::JS::MutableHandle<root::JS::Value>,
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSJitSetterCallArgs {
        pub _base: root::JS::MutableHandle<root::JS::Value>,
    }
    pub type JSJitGetterOp = ::std::option::Option<
        unsafe extern "C" fn(
            arg1: *mut root::JSContext,
            arg2: root::JS::Handle<*mut root::JSObject>,
            arg3: *mut ::std::os::raw::c_void,
            arg4: root::JSJitGetterCallArgs,
        ) -> bool,
    >;
    pub type JSJitSetterOp = ::std::option::Option<
        unsafe extern "C" fn(
            arg1: *mut root::JSContext,
            arg2: root::JS::Handle<*mut root::JSObject>,
            arg3: *mut ::std::os::raw::c_void,
            arg4: root::JSJitSetterCallArgs,
        ) -> bool,
    >;
    pub type JSJitMethodOp = ::std::option::Option<
        unsafe extern "C" fn(
            arg1: *mut root::JSContext,
            arg2: root::JS::Handle<*mut root::JSObject>,
            arg3: *mut ::std::os::raw::c_void,
            arg4: *const root::JSJitMethodCallArgs,
        ) -> bool,
    >;
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSJitInfo {
        pub __bindgen_anon_1: root::JSJitInfo__bindgen_ty_1,
        pub __bindgen_anon_2: root::JSJitInfo__bindgen_ty_2,
        pub __bindgen_anon_3: root::JSJitInfo__bindgen_ty_3,
        pub _bitfield_align_1: [u16; 0],
        pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 4usize]>,
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSJitInfo_OpType {
        Getter = 0,
        Setter = 1,
        Method = 2,
        StaticMethod = 3,
        InlinableNative = 4,
        TrampolineNative = 5,
        IgnoresReturnValueNative = 6,
        OpTypeCount = 7,
    }
    #[repr(i32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSJitInfo_ArgType {
        String = 1,
        Integer = 2,
        Double = 4,
        Boolean = 8,
        Object = 16,
        Null = 32,
        Numeric = 6,
        Primitive = 47,
        ObjectOrNull = 48,
        Any = 63,
        ArgTypeListEnd = -2147483648,
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSJitInfo_AliasSet {
        AliasNone = 0,
        AliasDOMSets = 1,
        AliasEverything = 2,
        AliasSetCount = 3,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSJitInfo__bindgen_ty_1 {
        pub getter: root::JSJitGetterOp,
        pub setter: root::JSJitSetterOp,
        pub method: root::JSJitMethodOp,
        pub staticMethod: root::JSNative,
        pub ignoresReturnValueMethod: root::JSNative,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSJitInfo__bindgen_ty_2 {
        pub protoID: u16,
        pub inlinableNative: root::js::jit::InlinableNative,
        pub trampolineNative: root::js::jit::TrampolineNative,
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union JSJitInfo__bindgen_ty_3 {
        pub depth: u16,
        pub nativeOp: u16,
    }
    impl JSJitInfo {
        #[inline]
        pub fn type_(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 4u8) as u32) }
        }
        #[inline]
        pub fn aliasSet_(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(4usize, 4u8) as u32) }
        }
        #[inline]
        pub fn returnType_(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(8usize, 8u8) as u32) }
        }
        #[inline]
        pub fn isInfallible(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(16usize, 1u8) as u32) }
        }
        #[inline]
        pub fn isMovable(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(17usize, 1u8) as u32) }
        }
        #[inline]
        pub fn isEliminatable(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(18usize, 1u8) as u32) }
        }
        #[inline]
        pub fn isAlwaysInSlot(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(19usize, 1u8) as u32) }
        }
        #[inline]
        pub fn isLazilyCachedInSlot(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(20usize, 1u8) as u32) }
        }
        #[inline]
        pub fn isTypedMethod(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(21usize, 1u8) as u32) }
        }
        #[inline]
        pub fn slotIndex(&self) -> u32 {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(22usize, 10u8) as u32) }
        }
        #[inline]
        pub fn new_bitfield_1(
            type_: u32,
            aliasSet_: u32,
            returnType_: u32,
            isInfallible: u32,
            isMovable: u32,
            isEliminatable: u32,
            isAlwaysInSlot: u32,
            isLazilyCachedInSlot: u32,
            isTypedMethod: u32,
            slotIndex: u32,
        ) -> root::__BindgenBitfieldUnit<[u8; 4usize]> {
            let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<[u8; 4usize]> = Default::default();
            __bindgen_bitfield_unit
                .set(
                    0usize,
                    4u8,
                    {
                        let type_: u32 = unsafe { ::std::mem::transmute(type_) };
                        type_ as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    4usize,
                    4u8,
                    {
                        let aliasSet_: u32 = unsafe { ::std::mem::transmute(aliasSet_) };
                        aliasSet_ as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    8usize,
                    8u8,
                    {
                        let returnType_: u32 = unsafe {
                            ::std::mem::transmute(returnType_)
                        };
                        returnType_ as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    16usize,
                    1u8,
                    {
                        let isInfallible: u32 = unsafe {
                            ::std::mem::transmute(isInfallible)
                        };
                        isInfallible as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    17usize,
                    1u8,
                    {
                        let isMovable: u32 = unsafe { ::std::mem::transmute(isMovable) };
                        isMovable as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    18usize,
                    1u8,
                    {
                        let isEliminatable: u32 = unsafe {
                            ::std::mem::transmute(isEliminatable)
                        };
                        isEliminatable as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    19usize,
                    1u8,
                    {
                        let isAlwaysInSlot: u32 = unsafe {
                            ::std::mem::transmute(isAlwaysInSlot)
                        };
                        isAlwaysInSlot as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    20usize,
                    1u8,
                    {
                        let isLazilyCachedInSlot: u32 = unsafe {
                            ::std::mem::transmute(isLazilyCachedInSlot)
                        };
                        isLazilyCachedInSlot as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    21usize,
                    1u8,
                    {
                        let isTypedMethod: u32 = unsafe {
                            ::std::mem::transmute(isTypedMethod)
                        };
                        isTypedMethod as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    22usize,
                    10u8,
                    {
                        let slotIndex: u32 = unsafe { ::std::mem::transmute(slotIndex) };
                        slotIndex as u64
                    },
                );
            __bindgen_bitfield_unit
        }
    }
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct JSTypedMethodJitInfo {
        pub base: root::JSJitInfo,
        pub argTypes: *const root::JSJitInfo_ArgType,
    }
    pub unsafe fn JS_NewInt8Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt8Array")
    }
    pub unsafe fn JS_NewInt8ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt8ArrayWithBuffer")
    }
    pub unsafe fn JS_NewUint8Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint8Array")
    }
    pub unsafe fn JS_NewUint8ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint8ArrayWithBuffer")
    }
    pub unsafe fn JS_NewInt16Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt16Array")
    }
    pub unsafe fn JS_NewInt16ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt16ArrayWithBuffer")
    }
    pub unsafe fn JS_NewUint16Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint16Array")
    }
    pub unsafe fn JS_NewUint16ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint16ArrayWithBuffer")
    }
    pub unsafe fn JS_NewInt32Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt32Array")
    }
    pub unsafe fn JS_NewInt32ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewInt32ArrayWithBuffer")
    }
    pub unsafe fn JS_NewUint32Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint32Array")
    }
    pub unsafe fn JS_NewUint32ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint32ArrayWithBuffer")
    }
    pub unsafe fn JS_NewFloat32Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewFloat32Array")
    }
    pub unsafe fn JS_NewFloat32ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewFloat32ArrayWithBuffer")
    }
    pub unsafe fn JS_NewFloat64Array(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewFloat64Array")
    }
    pub unsafe fn JS_NewFloat64ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewFloat64ArrayWithBuffer")
    }
    pub unsafe fn JS_NewUint8ClampedArray(
        cx: *mut root::JSContext,
        nelements: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint8ClampedArray")
    }
    pub unsafe fn JS_NewUint8ClampedArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewUint8ClampedArrayWithBuffer")
    }
    pub unsafe fn JS_NewBigInt64ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewBigInt64ArrayWithBuffer")
    }
    pub unsafe fn JS_NewBigUint64ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewBigUint64ArrayWithBuffer")
    }
    pub unsafe fn JS_NewFloat16ArrayWithBuffer(
        cx: *mut root::JSContext,
        arrayBuffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        length: i64,
    ) -> *mut root::JSObject {
        todo!("JS_NewFloat16ArrayWithBuffer")
    }
    pub unsafe fn JS_IsTypedArrayObject(obj: *mut root::JSObject) -> bool {
        todo!("JS_IsTypedArrayObject")
    }
    pub unsafe fn JS_IsArrayBufferViewObject(obj: *mut root::JSObject) -> bool {
        todo!("JS_IsArrayBufferViewObject")
    }
    pub unsafe fn JS_GetTypedArraySharedness(obj: *mut root::JSObject) -> bool {
        todo!("JS_GetTypedArraySharedness")
    }
    pub unsafe fn JS_GetArrayBufferViewType(
        obj: *mut root::JSObject,
    ) -> root::JS::Scalar::Type {
        todo!("JS_GetArrayBufferViewType")
    }
    pub unsafe fn JS_GetTypedArrayLength(obj: *mut root::JSObject) -> usize {
        todo!("JS_GetTypedArrayLength")
    }
    pub unsafe fn JS_GetArrayBufferViewByteLength(obj: *mut root::JSObject) -> usize {
        todo!("JS_GetArrayBufferViewByteLength")
    }
    pub unsafe fn JS_GetArrayBufferViewByteOffset(obj: *mut root::JSObject) -> usize {
        todo!("JS_GetArrayBufferViewByteOffset")
    }
    pub unsafe fn JS_GetArrayBufferViewBuffer(
        cx: *mut root::JSContext,
        obj: root::JS::Handle<*mut root::JSObject>,
        isSharedMemory: *mut bool,
    ) -> *mut root::JSObject {
        todo!("JS_GetArrayBufferViewBuffer")
    }
    pub unsafe fn JS_NewDataView(
        cx: *mut root::JSContext,
        buffer: root::JS::Handle<*mut root::JSObject>,
        byteOffset: usize,
        byteLength: usize,
    ) -> *mut root::JSObject {
        todo!("JS_NewDataView")
    }
    pub unsafe fn JS_GetInt8ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut i8 {
        todo!("JS_GetInt8ArrayData")
    }
    pub unsafe fn JS_GetUint8ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut u8 {
        todo!("JS_GetUint8ArrayData")
    }
    pub unsafe fn JS_GetInt16ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut i16 {
        todo!("JS_GetInt16ArrayData")
    }
    pub unsafe fn JS_GetUint16ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut u16 {
        todo!("JS_GetUint16ArrayData")
    }
    pub unsafe fn JS_GetInt32ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut i32 {
        todo!("JS_GetInt32ArrayData")
    }
    pub unsafe fn JS_GetUint32ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut u32 {
        todo!("JS_GetUint32ArrayData")
    }
    pub unsafe fn JS_GetFloat32ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut f32 {
        todo!("JS_GetFloat32ArrayData")
    }
    pub unsafe fn JS_GetFloat64ArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut f64 {
        todo!("JS_GetFloat64ArrayData")
    }
    pub unsafe fn JS_GetUint8ClampedArrayData(
        maybeWrapped: *mut root::JSObject,
        isSharedMemory: *mut bool,
        arg1: *const root::JS::AutoRequireNoGC,
    ) -> *mut u8 {
        todo!("JS_GetUint8ClampedArrayData")
    }
    #[repr(u32)]
    #[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
    pub enum JSErrNum {
        JSMSG_NOT_AN_ERROR = 0,
        JSMSG_NOT_DEFINED = 1,
        JSMSG_MORE_ARGS_NEEDED = 2,
        JSMSG_INCOMPATIBLE_PROTO = 3,
        JSMSG_INCOMPATIBLE_PROTO2 = 4,
        JSMSG_NO_CONSTRUCTOR = 5,
        JSMSG_BAD_SORT_ARG = 6,
        JSMSG_BAD_TOSORTED_ARG = 7,
        JSMSG_BAD_TYPEDARRAY_SORT_ARG = 8,
        JSMSG_READ_ONLY = 9,
        JSMSG_CANT_DELETE = 10,
        JSMSG_CANT_TRUNCATE_ARRAY = 11,
        JSMSG_NOT_FUNCTION = 12,
        JSMSG_PROPERTY_NOT_CALLABLE = 13,
        JSMSG_NOT_CONSTRUCTOR = 14,
        JSMSG_BOGUS_CONSTRUCTOR = 15,
        JSMSG_CANT_CONVERT_TO = 16,
        JSMSG_TOPRIMITIVE_NOT_CALLABLE = 17,
        JSMSG_TOPRIMITIVE_RETURNED_OBJECT = 18,
        JSMSG_NO_PROPERTIES = 19,
        JSMSG_PROPERTY_FAIL = 20,
        JSMSG_PROPERTY_FAIL_EXPR = 21,
        JSMSG_BAD_REGEXP_FLAG = 22,
        JSMSG_INVALID_DATA_VIEW_LENGTH = 23,
        JSMSG_OFFSET_LARGER_THAN_FILESIZE = 24,
        JSMSG_OFFSET_OUT_OF_BUFFER = 25,
        JSMSG_OFFSET_OUT_OF_DATAVIEW = 26,
        JSMSG_SPREAD_TOO_LARGE = 27,
        JSMSG_BAD_WEAKMAP_KEY = 28,
        JSMSG_WEAKMAP_KEY_CANT_BE_HELD_WEAKLY = 29,
        JSMSG_WEAKSET_VAL_CANT_BE_HELD_WEAKLY = 30,
        JSMSG_WEAKMAP_KEY_MUST_BE_AN_OBJECT = 31,
        JSMSG_WEAKSET_VAL_MUST_BE_AN_OBJECT = 32,
        JSMSG_BAD_GETTER_OR_SETTER = 33,
        JSMSG_BAD_ARRAY_LENGTH = 34,
        JSMSG_SOURCE_ARRAY_TOO_LONG = 35,
        JSMSG_PREV_DECLARATION = 36,
        JSMSG_REDECLARED_VAR = 37,
        JSMSG_MISMATCHED_PLACEMENT = 38,
        JSMSG_UNDECLARED_VAR = 39,
        JSMSG_GET_MISSING_PRIVATE = 40,
        JSMSG_SET_MISSING_PRIVATE = 41,
        JSMSG_GETTER_ONLY = 42,
        JSMSG_PRIVATE_SETTER_ONLY = 43,
        JSMSG_OVERWRITING_ACCESSOR = 44,
        JSMSG_INVALID_MAP_ITERABLE = 45,
        JSMSG_NESTING_GENERATOR = 46,
        JSMSG_INCOMPATIBLE_METHOD = 47,
        JSMSG_BAD_SURROGATE_CHAR = 48,
        JSMSG_UTF8_CHAR_TOO_LARGE = 49,
        JSMSG_MALFORMED_UTF8_CHAR = 50,
        JSMSG_BUILTIN_CTOR_NO_NEW = 51,
        JSMSG_EMPTY_ARRAY_REDUCE = 52,
        JSMSG_EMPTY_ITERATOR_REDUCE = 53,
        JSMSG_UNEXPECTED_TYPE = 54,
        JSMSG_MISSING_FUN_ARG = 55,
        JSMSG_OBJECT_REQUIRED = 56,
        JSMSG_OBJECT_REQUIRED_ARG = 57,
        JSMSG_OBJECT_REQUIRED_PROP_DESC = 58,
        JSMSG_OBJECT_REQUIRED_RET_OWNKEYS = 59,
        JSMSG_WRONG_TYPE_ARG = 60,
        JSMSG_SET_NON_OBJECT_RECEIVER = 61,
        JSMSG_INVALID_DESCRIPTOR = 62,
        JSMSG_OBJECT_NOT_EXTENSIBLE = 63,
        JSMSG_CANT_DEFINE_PROP_OBJECT_NOT_EXTENSIBLE = 64,
        JSMSG_CANT_REDEFINE_PROP = 65,
        JSMSG_CANT_REDEFINE_ARRAY_LENGTH = 66,
        JSMSG_CANT_DEFINE_PAST_ARRAY_LENGTH = 67,
        JSMSG_BAD_GET_SET_FIELD = 68,
        JSMSG_THROW_TYPE_ERROR = 69,
        JSMSG_NOT_EXPECTED_TYPE = 70,
        JSMSG_NOT_ITERABLE = 71,
        JSMSG_ALREADY_HAS_PRAGMA = 72,
        JSMSG_GET_ITER_RETURNED_PRIMITIVE = 73,
        JSMSG_ITER_METHOD_RETURNED_PRIMITIVE = 74,
        JSMSG_CANT_SET_PROTO = 75,
        JSMSG_CANT_SET_PROTO_OF = 76,
        JSMSG_CANT_SET_PROTO_CYCLE = 77,
        JSMSG_INVALID_ARG_TYPE = 78,
        JSMSG_TERMINATED = 79,
        JSMSG_CANT_CALL_CLASS_CONSTRUCTOR = 80,
        JSMSG_UNINITIALIZED_THIS = 81,
        JSMSG_BAD_DERIVED_RETURN = 82,
        JSMSG_BAD_HERITAGE = 83,
        JSMSG_NOT_OBJORNULL = 84,
        JSMSG_CONSTRUCTOR_DISABLED = 85,
        JSMSG_DISPOSE_NOT_CALLABLE = 86,
        JSMSG_DISPOSABLE_NOT_OBJ = 87,
        JSMSG_JSON_BAD_PARSE = 88,
        JSMSG_JSON_CYCLIC_VALUE = 89,
        JSMSG_JSON_RAW_EMPTY = 90,
        JSMSG_JSON_RAW_ARRAY_OR_OBJECT = 91,
        JSMSG_JSON_RAW_WHITESPACE = 92,
        JSMSG_ASSIGN_TO_CALL = 93,
        JSMSG_ASSIGN_TO_PRIVATE_METHOD = 94,
        JSMSG_BAD_INSTANCEOF_RHS = 95,
        JSMSG_BAD_PROTOTYPE = 96,
        JSMSG_IN_NOT_OBJECT = 97,
        JSMSG_IN_STRING = 98,
        JSMSG_TOO_MANY_CON_SPREADARGS = 99,
        JSMSG_TOO_MANY_FUN_SPREADARGS = 100,
        JSMSG_UNINITIALIZED_LEXICAL = 101,
        JSMSG_BAD_CONST_ASSIGN = 102,
        JSMSG_CANT_DECLARE_GLOBAL_BINDING = 103,
        JSMSG_INVALID_DATE = 104,
        JSMSG_BAD_TOISOSTRING_PROP = 105,
        JSMSG_BAD_URI = 106,
        JSMSG_INVALID_NORMALIZE_FORM = 107,
        JSMSG_NEGATIVE_REPETITION_COUNT = 108,
        JSMSG_NOT_A_CODEPOINT = 109,
        JSMSG_RESULTING_STRING_TOO_LARGE = 110,
        JSMSG_FLAGS_UNDEFINED_OR_NULL = 111,
        JSMSG_REQUIRES_GLOBAL_REGEXP = 112,
        JSMSG_BAD_RADIX = 113,
        JSMSG_PRECISION_RANGE = 114,
        JSMSG_BAD_APPLY_ARGS = 115,
        JSMSG_DEPRECATED_USAGE = 116,
        JSMSG_NO_REST_NAME = 117,
        JSMSG_PARAMETER_AFTER_REST = 118,
        JSMSG_TOO_MANY_ARGUMENTS = 119,
        JSMSG_CSP_BLOCKED_EVAL = 120,
        JSMSG_CSP_BLOCKED_FUNCTION = 121,
        JSMSG_CSP_BLOCKED_WASM = 122,
        JSMSG_ACCESSOR_DEF_DENIED = 123,
        JSMSG_DEAD_OBJECT = 124,
        JSMSG_OBJECT_ACCESS_DENIED = 125,
        JSMSG_PROPERTY_ACCESS_DENIED = 126,
        JSMSG_CANT_OPEN = 127,
        JSMSG_SUPPORT_NOT_ENABLED = 128,
        JSMSG_USER_DEFINED_ERROR = 129,
        JSMSG_ALLOC_OVERFLOW = 130,
        JSMSG_BAD_BYTECODE = 131,
        JSMSG_BUFFER_TOO_SMALL = 132,
        JSMSG_BYTECODE_TOO_BIG = 133,
        JSMSG_NEED_DIET = 134,
        JSMSG_OUT_OF_MEMORY = 135,
        JSMSG_OVER_RECURSED = 136,
        JSMSG_TOO_DEEP = 137,
        JSMSG_UNCAUGHT_EXCEPTION = 138,
        JSMSG_UNKNOWN_FORMAT = 139,
        JSMSG_UNSAFE_FILENAME = 140,
        JSMSG_ACCESSOR_WRONG_ARGS = 141,
        JSMSG_ARRAY_INIT_TOO_BIG = 142,
        JSMSG_AS_AFTER_IMPORT_STAR = 143,
        JSMSG_AS_AFTER_RESERVED_WORD = 144,
        JSMSG_AS_AFTER_STRING = 145,
        JSMSG_AWAIT_IN_PARAMETER = 146,
        JSMSG_AWAIT_OUTSIDE_ASYNC = 147,
        JSMSG_AWAIT_OUTSIDE_ASYNC_OR_MODULE = 148,
        JSMSG_TOP_LEVEL_AWAIT_NOT_SUPPORTED = 149,
        JSMSG_BAD_ARROW_ARGS = 150,
        JSMSG_BAD_CLASS_MEMBER_DEF = 151,
        JSMSG_BAD_COALESCE_MIXING = 152,
        JSMSG_BAD_CONST_DECL = 153,
        JSMSG_BAD_USING_DECL = 154,
        JSMSG_NO_DESTRUCT_IN_USING = 155,
        JSMSG_BAD_CONSTRUCTOR_DEF = 156,
        JSMSG_BAD_CONTINUE = 157,
        JSMSG_BAD_DESTRUCT_ASS = 158,
        JSMSG_BAD_DESTRUCT_TARGET = 159,
        JSMSG_BAD_DESTRUCT_PARENS = 160,
        JSMSG_BAD_DESTRUCT_DECL = 161,
        JSMSG_BAD_DUP_ARGS = 162,
        JSMSG_BAD_FOR_LEFTSIDE = 163,
        JSMSG_LEXICAL_DECL_DEFINES_LET = 164,
        JSMSG_BAD_STARTING_FOROF_LHS = 165,
        JSMSG_BAD_INCOP_OPERAND = 166,
        JSMSG_BAD_LEFTSIDE_OF_ASS = 167,
        JSMSG_BAD_LOCAL_STRING_EXPORT = 168,
        JSMSG_BAD_POW_LEFTSIDE = 169,
        JSMSG_BAD_PROP_ID = 170,
        JSMSG_BAD_RETURN_OR_YIELD = 171,
        JSMSG_BAD_STRICT_ASSIGN = 172,
        JSMSG_BAD_STRICT_ASSIGN_ARGUMENTS = 173,
        JSMSG_BAD_STRICT_ASSIGN_EVAL = 174,
        JSMSG_BAD_SWITCH = 175,
        JSMSG_BAD_SUPER = 176,
        JSMSG_BAD_SUPERPROP = 177,
        JSMSG_BAD_SUPERPRIVATE = 178,
        JSMSG_BAD_SUPERCALL = 179,
        JSMSG_BAD_ARGUMENTS = 180,
        JSMSG_BRACKET_AFTER_LIST = 181,
        JSMSG_BRACKET_IN_INDEX = 182,
        JSMSG_BRACKET_OPENED = 183,
        JSMSG_CATCH_IDENTIFIER = 184,
        JSMSG_CATCH_OR_FINALLY = 185,
        JSMSG_CATCH_WITHOUT_TRY = 186,
        JSMSG_CLASS_STATIC_PROTO = 187,
        JSMSG_COLON_AFTER_CASE = 188,
        JSMSG_COLON_AFTER_ID = 189,
        JSMSG_COLON_IN_COND = 190,
        JSMSG_COMP_PROP_UNTERM_EXPR = 191,
        JSMSG_CURLY_AFTER_BODY = 192,
        JSMSG_CURLY_OPENED = 193,
        JSMSG_CURLY_AFTER_CATCH = 194,
        JSMSG_CURLY_AFTER_FINALLY = 195,
        JSMSG_CURLY_AFTER_LIST = 196,
        JSMSG_CURLY_AFTER_TRY = 197,
        JSMSG_CURLY_BEFORE_BODY = 198,
        JSMSG_CURLY_BEFORE_CATCH = 199,
        JSMSG_CURLY_BEFORE_CLASS = 200,
        JSMSG_CURLY_BEFORE_FINALLY = 201,
        JSMSG_CURLY_BEFORE_SWITCH = 202,
        JSMSG_CURLY_BEFORE_TRY = 203,
        JSMSG_CURLY_IN_COMPOUND = 204,
        JSMSG_DECLARATION_AFTER_EXPORT = 205,
        JSMSG_DECLARATION_AFTER_IMPORT = 206,
        JSMSG_DECLARATION_AFTER_IMPORT_SOURCE = 207,
        JSMSG_DEPRECATED_DELETE_OPERAND = 208,
        JSMSG_DEPRECATED_OCTAL_LITERAL = 209,
        JSMSG_DEPRECATED_OCTAL_ESCAPE = 210,
        JSMSG_DEPRECATED_EIGHT_OR_NINE_ESCAPE = 211,
        JSMSG_DEPRECATED_PRAGMA = 212,
        JSMSG_DUPLICATE_CONSTRUCTOR = 213,
        JSMSG_DUPLICATE_EXPORT_NAME = 214,
        JSMSG_DUPLICATE_FORMAL = 215,
        JSMSG_DUPLICATE_LABEL = 216,
        JSMSG_DUPLICATE_PROTO_PROPERTY = 217,
        JSMSG_EQUAL_AS_ASSIGN = 218,
        JSMSG_EXPORT_DECL_AT_TOP_LEVEL = 219,
        JSMSG_FINALLY_WITHOUT_TRY = 220,
        JSMSG_FORBIDDEN_AS_STATEMENT = 221,
        JSMSG_FOR_AWAIT_OUTSIDE_ASYNC = 222,
        JSMSG_FROM_AFTER_IMPORT_CLAUSE = 223,
        JSMSG_FROM_AFTER_EXPORT_STAR = 224,
        JSMSG_GARBAGE_AFTER_INPUT = 225,
        JSMSG_IDSTART_AFTER_NUMBER = 226,
        JSMSG_BAD_ESCAPE = 227,
        JSMSG_MISSING_PRIVATE_NAME = 228,
        JSMSG_PRIVATE_DELETE = 229,
        JSMSG_MISSING_PRIVATE_DECL = 230,
        JSMSG_ILLEGAL_CHARACTER = 231,
        JSMSG_IMPORT_META_OUTSIDE_MODULE = 232,
        JSMSG_IMPORT_DECL_AT_TOP_LEVEL = 233,
        JSMSG_OF_AFTER_FOR_LOOP_DECL = 234,
        JSMSG_IN_AFTER_LEXICAL_FOR_DECL = 235,
        JSMSG_INVALID_FOR_IN_DECL_WITH_INIT = 236,
        JSMSG_INVALID_ID = 237,
        JSMSG_SEPARATOR_IN_ZERO_PREFIXED_NUMBER = 238,
        JSMSG_LABEL_NOT_FOUND = 239,
        JSMSG_GENERATOR_LABEL = 240,
        JSMSG_FUNCTION_LABEL = 241,
        JSMSG_SLOPPY_FUNCTION_LABEL = 242,
        JSMSG_LINE_BREAK_AFTER_THROW = 243,
        JSMSG_MALFORMED_ESCAPE = 244,
        JSMSG_MISSING_BINARY_DIGITS = 245,
        JSMSG_MISSING_EXPONENT = 246,
        JSMSG_MISSING_EXPR_AFTER_THROW = 247,
        JSMSG_MISSING_FORMAL = 248,
        JSMSG_MISSING_HEXDIGITS = 249,
        JSMSG_MISSING_OCTAL_DIGITS = 250,
        JSMSG_NUMBER_END_WITH_UNDERSCORE = 251,
        JSMSG_NUMBER_MULTIPLE_ADJACENT_UNDERSCORES = 252,
        JSMSG_MODULE_SPEC_AFTER_FROM = 253,
        JSMSG_NAME_AFTER_DOT = 254,
        JSMSG_NAMED_IMPORTS_OR_NAMESPACE_IMPORT = 255,
        JSMSG_NO_BINDING_NAME = 256,
        JSMSG_NO_EXPORT_NAME = 257,
        JSMSG_NO_IMPORT_NAME = 258,
        JSMSG_NO_VARIABLE_NAME = 259,
        JSMSG_PAREN_AFTER_ARGS = 260,
        JSMSG_PAREN_AFTER_CATCH = 261,
        JSMSG_PAREN_AFTER_COND = 262,
        JSMSG_PAREN_AFTER_FOR = 263,
        JSMSG_PAREN_AFTER_FORMAL = 264,
        JSMSG_PAREN_AFTER_FOR_CTRL = 265,
        JSMSG_PAREN_AFTER_SWITCH = 266,
        JSMSG_PAREN_AFTER_WITH = 267,
        JSMSG_PAREN_BEFORE_CATCH = 268,
        JSMSG_PAREN_BEFORE_COND = 269,
        JSMSG_PAREN_BEFORE_FORMAL = 270,
        JSMSG_PAREN_BEFORE_SWITCH = 271,
        JSMSG_PAREN_BEFORE_WITH = 272,
        JSMSG_PAREN_IN_PAREN = 273,
        JSMSG_PAREN_AFTER_DECORATOR = 274,
        JSMSG_RC_AFTER_EXPORT_SPEC_LIST = 275,
        JSMSG_RC_AFTER_IMPORT_SPEC_LIST = 276,
        JSMSG_RESERVED_ID = 277,
        JSMSG_REST_WITH_COMMA = 278,
        JSMSG_REST_WITH_DEFAULT = 279,
        JSMSG_SELFHOSTED_METHOD_CALL = 280,
        JSMSG_SELFHOSTED_LEXICAL = 281,
        JSMSG_SELFHOSTED_CLASS = 282,
        JSMSG_SEMI_AFTER_FOR_COND = 283,
        JSMSG_SEMI_AFTER_FOR_INIT = 284,
        JSMSG_SOURCE_TOO_LONG = 285,
        JSMSG_STMT_AFTER_RETURN = 286,
        JSMSG_STRICT_CODE_WITH = 287,
        JSMSG_STRICT_NON_SIMPLE_PARAMS = 288,
        JSMSG_TEMPLSTR_UNTERM_EXPR = 289,
        JSMSG_TOO_MANY_CASES = 290,
        JSMSG_TOO_MANY_CON_ARGS = 291,
        JSMSG_TOO_MANY_DEFAULTS = 292,
        JSMSG_TOO_MANY_FUN_ARGS = 293,
        JSMSG_TOO_MANY_LOCALS = 294,
        JSMSG_TOO_MANY_RESUME_INDEXES = 295,
        JSMSG_TOUGH_BREAK = 296,
        JSMSG_UNEXPECTED_TOKEN = 297,
        JSMSG_UNEXPECTED_TOKEN_NO_EXPECT = 298,
        JSMSG_UNEXPECTED_PARAMLIST_END = 299,
        JSMSG_UNNAMED_CLASS_STMT = 300,
        JSMSG_UNNAMED_FUNCTION_STMT = 301,
        JSMSG_UNPAIRED_SURROGATE_EXPORT = 302,
        JSMSG_UNTERMINATED_COMMENT = 303,
        JSMSG_UNTERMINATED_REGEXP = 304,
        JSMSG_UNTERMINATED_STATIC_CLASS_BLOCK = 305,
        JSMSG_EOF_BEFORE_END_OF_LITERAL = 306,
        JSMSG_EOL_BEFORE_END_OF_STRING = 307,
        JSMSG_EOF_IN_ESCAPE_IN_LITERAL = 308,
        JSMSG_USE_ASM_DIRECTIVE_FAIL = 309,
        JSMSG_VAR_HIDES_ARG = 310,
        JSMSG_WHILE_AFTER_DO = 311,
        JSMSG_YIELD_IN_PARAMETER = 312,
        JSMSG_YIELD_OUTSIDE_GENERATOR = 313,
        JSMSG_BAD_COLUMN_NUMBER = 314,
        JSMSG_BAD_LINE_NUMBER = 315,
        JSMSG_BAD_NEWTARGET = 316,
        JSMSG_BAD_NEW_OPTIONAL = 317,
        JSMSG_BAD_OPTIONAL_TEMPLATE = 318,
        JSMSG_ILLEGAL_PRIVATE_FIELD = 319,
        JSMSG_ILLEGAL_PRIVATE_NAME = 320,
        JSMSG_INVALID_PRIVATE_NAME_PRECEDENCE = 321,
        JSMSG_INVALID_PRIVATE_NAME_IN_UNARY_EXPR = 322,
        JSMSG_ILLEGAL_PRIVATE_EXOTIC = 323,
        JSMSG_PRIVATE_FIELD_DOUBLE = 324,
        JSMSG_PRIVATE_BRAND_DOUBLE = 325,
        JSMSG_CURLY_AFTER_WITH = 326,
        JSMSG_DUPLICATE_ATTRIBUTE_KEY = 327,
        JSMSG_COLON_AFTER_ATTRIBUTE_KEY = 328,
        JSMSG_WITH_CLAUSE_STRING_LITERAL = 329,
        JSMSG_ATTRIBUTE_KEY_EXPECTED = 330,
        JSMSG_RC_AFTER_IMPORT_ATTRIBUTE_LIST = 331,
        JSMSG_DECORATOR_NAME_EXPECTED = 332,
        JSMSG_CLASS_EXPECTED = 333,
        JSMSG_NO_IN_WITH_USING = 334,
        JSMSG_USING_OUTSIDE_BLOCK_OR_MODULE = 335,
        JSMSG_BAD_LEADING_UTF8_UNIT = 336,
        JSMSG_NOT_ENOUGH_CODE_UNITS = 337,
        JSMSG_BAD_TRAILING_UTF8_UNIT = 338,
        JSMSG_FORBIDDEN_UTF8_CODE_POINT = 339,
        JSMSG_BAD_CODE_UNITS = 340,
        JSMSG_CANT_CONVERT_TO_NARROW = 341,
        JSMSG_CANT_CONVERT_TO_WIDE = 342,
        JSMSG_CANT_CONVERT_WIDE_TO_UTF8 = 343,
        JSMSG_CANT_CONVERT_UTF8_TO_WIDE = 344,
        JSMSG_USE_ASM_TYPE_FAIL = 345,
        JSMSG_USE_ASM_LINK_FAIL = 346,
        JSMSG_USE_ASM_TYPE_OK = 347,
        JSMSG_USE_ASM_TYPE_OK_NO_TIME = 348,
        JSMSG_WASM_VERBOSE = 349,
        JSMSG_WASM_COMPILE_WARNING = 350,
        JSMSG_WASM_HUGE_MEMORY_FAILED = 351,
        JSMSG_WASM_COMPILE_ERROR = 352,
        JSMSG_WASM_BAD_IMPORT_TYPE = 353,
        JSMSG_WASM_BAD_IMPORT_SIG = 354,
        JSMSG_WASM_BAD_TAG_SIG = 355,
        JSMSG_WASM_BAD_IMP_ADDRESS = 356,
        JSMSG_WASM_BAD_IMP_SIZE = 357,
        JSMSG_WASM_BAD_IMP_MAX = 358,
        JSMSG_WASM_BAD_IMP_PAGE_SIZE = 359,
        JSMSG_WASM_IMP_SHARED_REQD = 360,
        JSMSG_WASM_IMP_SHARED_BANNED = 361,
        JSMSG_WASM_NO_SHMEM_LINK = 362,
        JSMSG_WASM_BAD_GLOB_MUT_LINK = 363,
        JSMSG_WASM_BAD_GLOB_TYPE_LINK = 364,
        JSMSG_WASM_BAD_TBL_TYPE_LINK = 365,
        JSMSG_WASM_IND_CALL_TO_NULL = 366,
        JSMSG_WASM_IND_CALL_BAD_SIG = 367,
        JSMSG_WASM_UNREACHABLE = 368,
        JSMSG_WASM_INTEGER_OVERFLOW = 369,
        JSMSG_WASM_INVALID_CONVERSION = 370,
        JSMSG_WASM_INT_DIVIDE_BY_ZERO = 371,
        JSMSG_WASM_OUT_OF_BOUNDS = 372,
        JSMSG_WASM_OUT_OF_BOUNDS_AT = 373,
        JSMSG_WASM_UNALIGNED_ACCESS = 374,
        JSMSG_WASM_WAKE_OVERFLOW = 375,
        JSMSG_WASM_DEREF_NULL = 376,
        JSMSG_WASM_BAD_CAST = 377,
        JSMSG_WASM_UNIMPLEMENTED = 378,
        JSMSG_WASM_MEM_IMP_LIMIT = 379,
        JSMSG_WASM_TABLE_IMP_LIMIT = 380,
        JSMSG_WASM_ARRAY_IMP_LIMIT = 381,
        JSMSG_WASM_ARRAY_NEW_ELEM_NOT_IMPLEMENTED = 382,
        JSMSG_WASM_BAD_RANGE = 383,
        JSMSG_WASM_BAD_GROW = 384,
        JSMSG_WASM_MAX_LT_INITIAL = 385,
        JSMSG_WASM_TABLE_OUT_OF_BOUNDS = 386,
        JSMSG_WASM_BAD_ENFORCE_RANGE = 387,
        JSMSG_WASM_BAD_BUF_ARG = 388,
        JSMSG_WASM_BAD_MOD_ARG = 389,
        JSMSG_WASM_BAD_BUF_MOD_ARG = 390,
        JSMSG_WASM_BAD_DESC_ARG = 391,
        JSMSG_WASM_BAD_IMPORT_ARG = 392,
        JSMSG_WASM_BAD_IMPORT_FIELD = 393,
        JSMSG_WASM_BAD_REF_NONNULLABLE_VALUE = 394,
        JSMSG_WASM_BAD_FUNCREF_VALUE = 395,
        JSMSG_WASM_BAD_NULL_EXNREF_VALUE = 396,
        JSMSG_WASM_BAD_NULL_CONTREF_VALUE = 397,
        JSMSG_WASM_BAD_NULL_EXTERNREF_VALUE = 398,
        JSMSG_WASM_BAD_NULL_FUNCREF_VALUE = 399,
        JSMSG_WASM_BAD_NULL_ANYREF_VALUE = 400,
        JSMSG_WASM_BAD_EQREF_VALUE = 401,
        JSMSG_WASM_BAD_I31REF_VALUE = 402,
        JSMSG_WASM_BAD_STRUCTREF_VALUE = 403,
        JSMSG_WASM_BAD_ARRAYREF_VALUE = 404,
        JSMSG_WASM_BAD_TYPEREF_VALUE = 405,
        JSMSG_WASM_BAD_VAL_TYPE = 406,
        JSMSG_WASM_BAD_STRING_VAL_TYPE = 407,
        JSMSG_WASM_BAD_STRING_ADDR_TYPE = 408,
        JSMSG_WASM_BAD_EXN_ARG = 409,
        JSMSG_WASM_BAD_EXN_PAYLOAD = 410,
        JSMSG_WASM_BAD_EXN_PAYLOAD_LEN = 411,
        JSMSG_WASM_BAD_EXN_TAG = 412,
        JSMSG_WASM_BAD_JSTAG_WRAP = 413,
        JSMSG_WASM_BAD_EXN_TAG_PARAMS = 414,
        JSMSG_WASM_BAD_EXN_OPTIONS = 415,
        JSMSG_WASM_BAD_FUNCTION_TYPE = 416,
        JSMSG_WASM_BAD_FUNCTION_VALUE = 417,
        JSMSG_WASM_BAD_COMPILE_OPTIONS = 418,
        JSMSG_WASM_DUPLICATE_BUILTIN = 419,
        JSMSG_WASM_BAD_CODEPOINT = 420,
        JSMSG_WASM_NO_TRANSFER = 421,
        JSMSG_WASM_TEXT_FAIL = 422,
        JSMSG_WASM_MISSING_MAXIMUM = 423,
        JSMSG_WASM_GLOBAL_IMMUTABLE = 424,
        JSMSG_WASM_WRONG_NUMBER_OF_VALUES = 425,
        JSMSG_WASM_NONSHARED_WAIT = 426,
        JSMSG_WASM_SUPPLY_ONLY_ONE = 427,
        JSMSG_WASM_MISSING_REQUIRED = 428,
        JSMSG_WASM_MODIFIED_GC_OBJECT = 429,
        JSMSG_WASM_ARRAYBUFFER_PAGE_MULTIPLE = 430,
        JSMSG_WASM_ARRAYBUFFER_CANNOT_SHRINK = 431,
        JSMSG_WASM_MEMORY_NOT_RESIZABLE = 432,
        JSMSG_WASM_ESM_RESERVED_MODULE_NAME = 433,
        JSMSG_WASM_ESM_RESERVED_FIELD_NAME = 434,
        JSMSG_WASM_ESM_RESERVED_EXPORT_NAME = 435,
        JSMSG_WASM_LEGACY_EXCEPTIONS_DEPRECATED = 436,
        JSMSG_USE_ASM_DEPRECATED = 437,
        JSMSG_JSPI_INVALID_STATE = 438,
        JSMSG_JSPI_SUSPEND_ERROR = 439,
        JSMSG_BAD_GETPROTOTYPEOF_TRAP_RETURN = 440,
        JSMSG_INCONSISTENT_GETPROTOTYPEOF_TRAP = 441,
        JSMSG_PROXY_SETPROTOTYPEOF_RETURNED_FALSE = 442,
        JSMSG_INCONSISTENT_SETPROTOTYPEOF_TRAP = 443,
        JSMSG_CANT_CHANGE_EXTENSIBILITY = 444,
        JSMSG_CANT_DEFINE_INVALID = 445,
        JSMSG_CANT_DEFINE_NEW = 446,
        JSMSG_CANT_DEFINE_NE_AS_NC = 447,
        JSMSG_PROXY_DEFINE_RETURNED_FALSE = 448,
        JSMSG_PROXY_DELETE_RETURNED_FALSE = 449,
        JSMSG_PROXY_PREVENTEXTENSIONS_RETURNED_FALSE = 450,
        JSMSG_PROXY_SET_RETURNED_FALSE = 451,
        JSMSG_CANT_REPORT_AS_NON_EXTENSIBLE = 452,
        JSMSG_CANT_DELETE_NON_EXTENSIBLE = 453,
        JSMSG_CANT_REPORT_C_AS_NC = 454,
        JSMSG_CANT_REPORT_E_AS_NE = 455,
        JSMSG_CANT_REPORT_INVALID = 456,
        JSMSG_CANT_REPORT_NC_AS_NE = 457,
        JSMSG_CANT_REPORT_NEW = 458,
        JSMSG_CANT_REPORT_NE_AS_NC = 459,
        JSMSG_CANT_REPORT_W_AS_NW = 460,
        JSMSG_CANT_SET_NW_NC = 461,
        JSMSG_CANT_SET_WO_SETTER = 462,
        JSMSG_CANT_SKIP_NC = 463,
        JSMSG_OWNKEYS_STR_SYM = 464,
        JSMSG_OWNKEYS_DUPLICATE = 465,
        JSMSG_MUST_REPORT_SAME_VALUE = 466,
        JSMSG_MUST_REPORT_UNDEFINED = 467,
        JSMSG_PROXY_CONSTRUCT_OBJECT = 468,
        JSMSG_PROXY_EXTENSIBILITY = 469,
        JSMSG_PROXY_GETOWN_OBJORUNDEF = 470,
        JSMSG_PROXY_REVOKED = 471,
        JSMSG_BAD_TRAP = 472,
        JSMSG_SC_BAD_CLONE_VERSION = 473,
        JSMSG_SC_BAD_SERIALIZED_DATA = 474,
        JSMSG_SC_DUP_TRANSFERABLE = 475,
        JSMSG_SC_NOT_TRANSFERABLE = 476,
        JSMSG_SC_TRANSFERABLE_TWICE = 477,
        JSMSG_SC_UNSUPPORTED_TYPE = 478,
        JSMSG_SC_NOT_CLONABLE = 479,
        JSMSG_SC_NOT_CLONABLE_WITH_COOP_COEP = 480,
        JSMSG_SC_SAB_DISABLED = 481,
        JSMSG_SC_SAB_REFCNT_OFLO = 482,
        JSMSG_SC_SHMEM_TRANSFERABLE = 483,
        JSMSG_SC_SHMEM_POLICY = 484,
        JSMSG_ASSIGN_FUNCTION_OR_NULL = 485,
        JSMSG_DEBUG_BAD_LINE = 486,
        JSMSG_DEBUG_BAD_OFFSET = 487,
        JSMSG_DEBUG_BREAKPOINT_NOT_ALLOWED = 488,
        JSMSG_DEBUG_BAD_REFERENT = 489,
        JSMSG_DEBUG_BAD_RESUMPTION = 490,
        JSMSG_DEBUG_RESUMPTION_CONFLICT = 491,
        JSMSG_DEBUG_CANT_DEBUG_GLOBAL = 492,
        JSMSG_DEBUG_SAME_COMPARTMENT = 493,
        JSMSG_DEBUG_CCW_REQUIRED = 494,
        JSMSG_DEBUG_COMPARTMENT_MISMATCH = 495,
        JSMSG_DEBUG_LOOP = 496,
        JSMSG_DEBUG_NOT_DEBUGGEE = 497,
        JSMSG_DEBUG_NOT_DEBUGGING = 498,
        JSMSG_DEBUG_NOT_IDLE = 499,
        JSMSG_DEBUG_NOT_ON_STACK = 500,
        JSMSG_DEBUG_NOT_ON_STACK_OR_SUSPENDED = 501,
        JSMSG_DEBUG_NO_ENV_OBJECT = 502,
        JSMSG_DEBUG_PROTO = 503,
        JSMSG_DEBUG_WRONG_OWNER = 504,
        JSMSG_DEBUG_OPTIMIZED_OUT = 505,
        JSMSG_DEBUG_OPTIMIZED_OUT_FUN = 506,
        JSMSG_DEBUG_FORCED_RETURN_DISALLOWED = 507,
        JSMSG_DEBUG_RESUMPTION_VALUE_DISALLOWED = 508,
        JSMSG_DEBUG_VARIABLE_NOT_FOUND = 509,
        JSMSG_DEBUG_WRAPPER_IN_WAY = 510,
        JSMSG_DEBUGGEE_WOULD_RUN = 511,
        JSMSG_NOT_CALLABLE_OR_UNDEFINED = 512,
        JSMSG_NOT_TRACKING_ALLOCATIONS = 513,
        JSMSG_OBJECT_METADATA_CALLBACK_ALREADY_SET = 514,
        JSMSG_QUERY_INNERMOST_WITHOUT_LINE_URL = 515,
        JSMSG_QUERY_LINE_WITHOUT_URL = 516,
        JSMSG_QUERY_USE_START_AND_END_TOGETHER = 517,
        JSMSG_QUERY_START_LINE_IS_AFTER_END = 518,
        JSMSG_DEBUG_CANT_SET_OPT_ENV = 519,
        JSMSG_DEBUG_INVISIBLE_COMPARTMENT = 520,
        JSMSG_DEBUG_CENSUS_BREAKDOWN = 521,
        JSMSG_DEBUG_CENSUS_BREAKDOWN_NESTED = 522,
        JSMSG_DEBUG_PROMISE_NOT_RESOLVED = 523,
        JSMSG_DEBUG_PROMISE_NOT_FULFILLED = 524,
        JSMSG_DEBUG_PROMISE_NOT_REJECTED = 525,
        JSMSG_DEBUG_NO_BINARY_SOURCE = 526,
        JSMSG_DEBUG_EXCLUSIVE_FRAME_COVERAGE = 527,
        JSMSG_DEBUG_EXCLUSIVE_EXECUTION_TRACE_COVERAGE = 528,
        JSMSG_NATIVE_TRACING_BUFFER_MALFORMED = 529,
        JSMSG_TESTING_SCRIPTS_ONLY = 530,
        JSMSG_INVALID_ARGS = 531,
        JSMSG_TRACELOGGER_ENABLE_FAIL = 532,
        JSMSG_DATE_NOT_FINITE = 533,
        JSMSG_DUPLICATE_VARIANT_SUBTAG = 534,
        JSMSG_INTERNAL_INTL_ERROR = 535,
        JSMSG_INVALID_CURRENCY_CODE = 536,
        JSMSG_INVALID_UNIT_IDENTIFIER = 537,
        JSMSG_INVALID_DIGITS_VALUE = 538,
        JSMSG_INVALID_KEY = 539,
        JSMSG_INVALID_LANGUAGE_TAG = 540,
        JSMSG_INVALID_LOCALES_ELEMENT = 541,
        JSMSG_INVALID_LOCALE_MATCHER = 542,
        JSMSG_INVALID_OPTION_VALUE = 543,
        JSMSG_INVALID_DATETIME_OPTION = 544,
        JSMSG_INVALID_DATETIME_STYLE = 545,
        JSMSG_UNDEFINED_CURRENCY = 546,
        JSMSG_UNDEFINED_UNIT = 547,
        JSMSG_UNDEFINED_DATE = 548,
        JSMSG_UNDEFINED_NUMBER = 549,
        JSMSG_UNDEFINED_TYPE = 550,
        JSMSG_NAN_NUMBER_RANGE = 551,
        JSMSG_INVALID_NUMBER_OPTION = 552,
        JSMSG_UNEQUAL_FRACTION_DIGITS = 553,
        JSMSG_INTL_DURATION_INVALID_NON_NUMERIC_OPTION = 554,
        JSMSG_INTL_DURATION_INVALID_DISPLAY_OPTION = 555,
        JSMSG_INTL_DURATION_INVALID_DISPLAY_OPTION_DEFAULT_STYLE = 556,
        JSMSG_INTL_DURATION_INVALID_DISPLAY_OPTION_DEFAULT_DISPLAY = 557,
        JSMSG_INVALID_FORMAT_OPTIONS = 558,
        JSMSG_ISLAMIC_FALLBACK = 559,
        JSMSG_BAD_CLASS_RANGE = 560,
        JSMSG_ESCAPE_AT_END_OF_REGEXP = 561,
        JSMSG_EXEC_NOT_OBJORNULL = 562,
        JSMSG_INVALID_DECIMAL_ESCAPE = 563,
        JSMSG_INVALID_GROUP = 564,
        JSMSG_REPEATED_FLAG = 565,
        JSMSG_INVALID_FLAG_GROUP = 566,
        JSMSG_INVALID_IDENTITY_ESCAPE = 567,
        JSMSG_INVALID_UNICODE_ESCAPE = 568,
        JSMSG_MISSING_PAREN = 569,
        JSMSG_NEWREGEXP_FLAGGED = 570,
        JSMSG_NOTHING_TO_REPEAT = 571,
        JSMSG_NUMBERS_OUT_OF_ORDER = 572,
        JSMSG_RANGE_WITH_CLASS_ESCAPE = 573,
        JSMSG_RAW_BRACKET_IN_REGEXP = 574,
        JSMSG_TOO_MANY_PARENS = 575,
        JSMSG_UNICODE_OVERFLOW = 576,
        JSMSG_UNMATCHED_RIGHT_PAREN = 577,
        JSMSG_UNTERM_CLASS = 578,
        JSMSG_INVALID_PROPERTY_NAME = 579,
        JSMSG_INVALID_CLASS_PROPERTY_NAME = 580,
        JSMSG_INCOMPLETE_QUANTIFIER = 581,
        JSMSG_INVALID_QUANTIFIER = 582,
        JSMSG_INVALID_CAPTURE_NAME = 583,
        JSMSG_DUPLICATE_CAPTURE_NAME = 584,
        JSMSG_INVALID_NAMED_REF = 585,
        JSMSG_INVALID_NAMED_CAPTURE_REF = 586,
        JSMSG_INCOMPATIBLE_REGEXP_GETTER = 587,
        JSMSG_INCOMPATIBLE_REGEXP_METHOD = 588,
        JSMSG_INVALID_CLASS_SET_OP = 589,
        JSMSG_INVALID_CHAR_IN_CLASS = 590,
        JSMSG_NEGATED_CLASS_WITH_STR = 591,
        JSMSG_MULTIPLE_FLAG_DASHES = 592,
        JSMSG_INCOMPATIBLE_RECEIVER = 593,
        JSMSG_REGEXP_STATIC_EMPTY = 594,
        JSMSG_REGEXP_CROSS_REALM = 595,
        JSMSG_REGEXP_LEGACY_FEATURES_DISABLED = 596,
        JSMSG_TYPEDOBJECT_SETTING_IMMUTABLE = 597,
        JSMSG_TOO_LONG_ARRAY = 598,
        JSMSG_BAD_INDEX = 599,
        JSMSG_DEFINE_BAD_INDEX = 600,
        JSMSG_NON_ARRAY_BUFFER_RETURNED = 601,
        JSMSG_SAME_ARRAY_BUFFER_RETURNED = 602,
        JSMSG_SHORT_ARRAY_BUFFER_RETURNED = 603,
        JSMSG_TYPED_ARRAY_BAD_ARGS = 604,
        JSMSG_TYPED_ARRAY_DETACHED = 605,
        JSMSG_ARRAYBUFFER_IMMUTABLE = 606,
        JSMSG_ARRAYBUFFER_LENGTH_PINNED = 607,
        JSMSG_TYPED_ARRAY_RESIZED_BOUNDS = 608,
        JSMSG_TYPED_ARRAY_CONSTRUCT_OFFSET_BOUNDS = 609,
        JSMSG_TYPED_ARRAY_CONSTRUCT_OFFSET_MISALIGNED = 610,
        JSMSG_TYPED_ARRAY_CONSTRUCT_OFFSET_LENGTH_BOUNDS = 611,
        JSMSG_TYPED_ARRAY_CONSTRUCT_ARRAY_LENGTH_BOUNDS = 612,
        JSMSG_TYPED_ARRAY_CONSTRUCT_TOO_LARGE = 613,
        JSMSG_TYPED_ARRAY_BAD_HEX_STRING_LENGTH = 614,
        JSMSG_TYPED_ARRAY_BAD_HEX_DIGIT = 615,
        JSMSG_TYPED_ARRAY_BAD_BASE64_ALPHABET = 616,
        JSMSG_TYPED_ARRAY_BAD_BASE64_LAST_CHUNK_HANDLING = 617,
        JSMSG_TYPED_ARRAY_BAD_BASE64_CHAR = 618,
        JSMSG_TYPED_ARRAY_BAD_INCOMPLETE_CHUNK = 619,
        JSMSG_TYPED_ARRAY_BAD_BASE64_AFTER_PADDING = 620,
        JSMSG_TYPED_ARRAY_MISSING_BASE64_PADDING = 621,
        JSMSG_TYPED_ARRAY_EXTRA_BASE64_BITS = 622,
        JSMSG_TYPED_ARRAY_CALL_OR_CONSTRUCT = 623,
        JSMSG_NON_TYPED_ARRAY_RETURNED = 624,
        JSMSG_SHORT_TYPED_ARRAY_RETURNED = 625,
        JSMSG_TYPED_ARRAY_NOT_COMPATIBLE = 626,
        JSMSG_ARRAYBUFFER_REQUIRED = 627,
        JSMSG_ARRAYBUFFER_LENGTH_LARGER_THAN_MAXIMUM = 628,
        JSMSG_ARRAYBUFFER_NON_RESIZABLE = 629,
        JSMSG_ARRAYBUFFER_COPY_RANGE = 630,
        JSMSG_SHARED_ARRAY_BAD_LENGTH = 631,
        JSMSG_NON_SHARED_ARRAY_BUFFER_RETURNED = 632,
        JSMSG_SAME_SHARED_ARRAY_BUFFER_RETURNED = 633,
        JSMSG_SHORT_SHARED_ARRAY_BUFFER_RETURNED = 634,
        JSMSG_SHARED_ARRAY_LENGTH_SMALLER_THAN_CURRENT = 635,
        JSMSG_BAD_PARSE_NODE = 636,
        JSMSG_SYMBOL_TO_STRING = 637,
        JSMSG_SYMBOL_TO_NUMBER = 638,
        JSMSG_ATOMICS_BAD_ARRAY = 639,
        JSMSG_ATOMICS_WAIT_NOT_ALLOWED = 640,
        JSMSG_ATOMICS_PAUSE_BAD_COUNT = 641,
        JSMSG_CANT_SET_INTERPOSED = 642,
        JSMSG_CANT_DEFINE_WINDOW_ELEMENT = 643,
        JSMSG_CANT_DELETE_WINDOW_ELEMENT = 644,
        JSMSG_CANT_DEFINE_WINDOW_NAMED_PROPERTY = 645,
        JSMSG_CANT_DELETE_WINDOW_NAMED_PROPERTY = 646,
        JSMSG_CANT_PREVENT_EXTENSIONS = 647,
        JSMSG_CANT_DEFINE_WINDOW_NC = 648,
        JSMSG_NO_NAMED_SETTER = 649,
        JSMSG_NO_INDEXED_SETTER = 650,
        JSMSG_NOT_DATA_DESCRIPTOR = 651,
        JSMSG_CANT_DELETE_SUPER = 652,
        JSMSG_REINIT_THIS = 653,
        JSMSG_MODULE_NO_EXPORT = 654,
        JSMSG_MODULE_CIRCULAR_IMPORT = 655,
        JSMSG_MODULE_AMBIGUOUS = 656,
        JSMSG_MISSING_EXPORT = 657,
        JSMSG_BAD_MODULE_STATUS = 658,
        JSMSG_DYNAMIC_IMPORT_FAILED = 659,
        JSMSG_DYNAMIC_IMPORT_NOT_SUPPORTED = 660,
        JSMSG_BAD_MODULE_TYPE = 661,
        JSMSG_ABSTRACT_MODULE_SOURCE_CTOR = 662,
        JSMSG_MODULE_SOURCE_NOT_AVAILABLE = 663,
        JSMSG_WASM_ESM_EVAL_NOT_SUPPORTED = 664,
        JSMSG_IMPORT_MAPS_PARSE_FAILED = 665,
        JSMSG_IMPORT_MAPS_NOT_A_MAP = 666,
        JSMSG_IMPORT_MAPS_IMPORTS_NOT_A_MAP = 667,
        JSMSG_IMPORT_MAPS_SCOPES_NOT_A_MAP = 668,
        JSMSG_IMPORT_MAPS_SCOPE_VALUE_NOT_A_MAP = 669,
        JSMSG_IMPORT_MAPS_INTEGRITY_NOT_A_MAP = 670,
        JSMSG_IMPORT_ATTRIBUTES_STATIC_IMPORT_UNSUPPORTED_ATTRIBUTE = 671,
        JSMSG_IMPORT_ATTRIBUTES_DYNAMIC_IMPORT_UNSUPPORTED_ATTRIBUTE = 672,
        JSMSG_CANNOT_RESOLVE_PROMISE_WITH_ITSELF = 673,
        JSMSG_PROMISE_CAPABILITY_HAS_SOMETHING_ALREADY = 674,
        JSMSG_PROMISE_RESOLVE_FUNCTION_NOT_CALLABLE = 675,
        JSMSG_PROMISE_REJECT_FUNCTION_NOT_CALLABLE = 676,
        JSMSG_PROMISE_ERROR_IN_WRAPPED_REJECTION_REASON = 677,
        JSMSG_PROMISE_ANY_REJECTION = 678,
        JSMSG_RETURN_NOT_CALLABLE = 679,
        JSMSG_ITERATOR_NO_THROW = 680,
        JSMSG_UNHANDLABLE_PROMISE_REJECTION_WARNING = 681,
        JSMSG_UNHANDLABLE_PROMISE_RESOLUTION_WARNING = 682,
        JSMSG_FOR_AWAIT_NOT_OF = 683,
        JSMSG_NOT_AN_ASYNC_GENERATOR = 684,
        JSMSG_GET_ASYNC_ITER_RETURNED_PRIMITIVE = 685,
        JSMSG_SUSPENDED_QUEUE_NOT_EMPTY = 686,
        JSMSG_WASM_ERROR_CONSUMING_RESPONSE = 687,
        JSMSG_WASM_BAD_RESPONSE_VALUE = 688,
        JSMSG_WASM_BAD_RESPONSE_MIME_TYPE = 689,
        JSMSG_WASM_BAD_RESPONSE_CORS_SAME_ORIGIN = 690,
        JSMSG_WASM_BAD_RESPONSE_STATUS = 691,
        JSMSG_WASM_RESPONSE_ALREADY_CONSUMED = 692,
        JSMSG_BIGINT_TO_NUMBER = 693,
        JSMSG_NONINTEGER_NUMBER_TO_BIGINT = 694,
        JSMSG_BIGINT_TOO_LARGE = 695,
        JSMSG_BIGINT_DIVISION_BY_ZERO = 696,
        JSMSG_BIGINT_NEGATIVE_EXPONENT = 697,
        JSMSG_BIGINT_INVALID_SYNTAX = 698,
        JSMSG_BIGINT_NOT_SERIALIZABLE = 699,
        JSMSG_NOT_A_FINALIZATION_REGISTRY = 700,
        JSMSG_BAD_FINALIZATION_REGISTRY_TARGET = 701,
        JSMSG_BAD_HELD_VALUE = 702,
        JSMSG_BAD_UNREGISTER_TOKEN = 703,
        JSMSG_BAD_FINALIZATION_REGISTRY_OBJECT = 704,
        JSMSG_NOT_A_WEAK_REF = 705,
        JSMSG_BAD_WEAKREF_TARGET = 706,
        JSMSG_NEGATIVE_LIMIT = 707,
        JSMSG_INVALID_CHUNKSIZE = 708,
        JSMSG_INVALID_WINDOWSIZE = 709,
        JSMSG_INVALID_SKIP_COUNT = 710,
        JSMSG_INVALID_UNDERSIZED_OPTION_VALUE = 711,
        JSMSG_ITERATOR_ZIP_INVALID_OPTION_TYPE = 712,
        JSMSG_ITERATOR_ZIP_INVALID_OPTION_VALUE = 713,
        JSMSG_ITERATOR_ZIP_STRICT_OPEN_ITERATOR = 714,
        JSMSG_SET_NEGATIVE_SIZE = 715,
        JSMSG_DECORATOR_INVALID_RETURN_TYPE = 716,
        JSMSG_DECORATOR_FUZZING_UNSAFE = 717,
        JSMSG_DECORATOR_COMPUTED_NYI = 718,
        JSMSG_TEMPORAL_INVALID_UNIT_RANGE = 719,
        JSMSG_TEMPORAL_INVALID_UNIT_OPTION = 720,
        JSMSG_TEMPORAL_INVALID_NUMBER = 721,
        JSMSG_TEMPORAL_INVALID_INTEGER = 722,
        JSMSG_TEMPORAL_MISSING_OPTION = 723,
        JSMSG_TEMPORAL_MISSING_PROPERTY = 724,
        JSMSG_TEMPORAL_UNEXPECTED_PROPERTY = 725,
        JSMSG_TEMPORAL_MISSING_TEMPORAL_FIELDS = 726,
        JSMSG_TEMPORAL_INSTANT_INVALID = 727,
        JSMSG_TEMPORAL_INSTANT_NONINTEGER = 728,
        JSMSG_TEMPORAL_INSTANT_BAD_DURATION = 729,
        JSMSG_TEMPORAL_TIMEZONE_INVALID_IDENTIFIER = 730,
        JSMSG_TEMPORAL_TIMEZONE_INCOMPATIBLE = 731,
        JSMSG_TEMPORAL_TIMEZONE_INSTANT_AMBIGUOUS = 732,
        JSMSG_TEMPORAL_TIMEZONE_INSTANT_AMBIGUOUS_DATE_SKIPPED = 733,
        JSMSG_TEMPORAL_DURATION_INVALID_SIGN = 734,
        JSMSG_TEMPORAL_DURATION_INVALID_NON_FINITE = 735,
        JSMSG_TEMPORAL_DURATION_INVALID_NORMALIZED_TIME = 736,
        JSMSG_TEMPORAL_DURATION_MISSING_UNIT = 737,
        JSMSG_TEMPORAL_DURATION_NOT_INTEGER = 738,
        JSMSG_TEMPORAL_DURATION_MISSING_UNIT_SPECIFIER = 739,
        JSMSG_TEMPORAL_DURATION_UNCOMPARABLE = 740,
        JSMSG_TEMPORAL_CALENDAR_INVALID_ID = 741,
        JSMSG_TEMPORAL_CALENDAR_MISSING_FIELD = 742,
        JSMSG_TEMPORAL_CALENDAR_OVERFLOW_FIELD = 743,
        JSMSG_TEMPORAL_CALENDAR_INVALID_MONTHCODE = 744,
        JSMSG_TEMPORAL_CALENDAR_INVALID_ERA = 745,
        JSMSG_TEMPORAL_CALENDAR_INCOMPATIBLE = 746,
        JSMSG_TEMPORAL_CALENDAR_INCOMPATIBLE_YEAR = 747,
        JSMSG_TEMPORAL_CALENDAR_INCOMPATIBLE_MONTHCODE = 748,
        JSMSG_TEMPORAL_CALENDAR_INTERNAL_ERROR = 749,
        JSMSG_TEMPORAL_PLAIN_DATE_INVALID = 750,
        JSMSG_TEMPORAL_PLAIN_DATE_INVALID_VALUE = 751,
        JSMSG_TEMPORAL_PLAIN_DATE_TIME_INVALID = 752,
        JSMSG_TEMPORAL_PLAIN_TIME_INVALID = 753,
        JSMSG_TEMPORAL_PLAIN_TIME_INVALID_VALUE = 754,
        JSMSG_TEMPORAL_PLAIN_TIME_MISSING_UNIT = 755,
        JSMSG_TEMPORAL_PLAIN_MONTH_DAY_INVALID = 756,
        JSMSG_TEMPORAL_PLAIN_YEAR_MONTH_INVALID = 757,
        JSMSG_TEMPORAL_PLAIN_YEAR_MONTH_BAD_DURATION = 758,
        JSMSG_TEMPORAL_ZONED_DATE_TIME_NO_TIME_FOUND = 759,
        JSMSG_TEMPORAL_ZONED_DATE_TIME_INCONSISTENT_INSTANT = 760,
        JSMSG_TEMPORAL_PARSER_NEGATIVE_ZERO_YEAR = 761,
        JSMSG_TEMPORAL_PARSER_MISSING_EXTENDED_YEAR = 762,
        JSMSG_TEMPORAL_PARSER_MISSING_YEAR = 763,
        JSMSG_TEMPORAL_PARSER_MISSING_MONTH = 764,
        JSMSG_TEMPORAL_PARSER_MISSING_DAY = 765,
        JSMSG_TEMPORAL_PARSER_MISSING_HOUR = 766,
        JSMSG_TEMPORAL_PARSER_MISSING_MINUTE = 767,
        JSMSG_TEMPORAL_PARSER_MISSING_SECOND = 768,
        JSMSG_TEMPORAL_PARSER_MISSING_TIMEZONE_SIGN = 769,
        JSMSG_TEMPORAL_PARSER_INVALID_MONTH = 770,
        JSMSG_TEMPORAL_PARSER_INVALID_DAY = 771,
        JSMSG_TEMPORAL_PARSER_INVALID_HOUR = 772,
        JSMSG_TEMPORAL_PARSER_INVALID_MINUTE = 773,
        JSMSG_TEMPORAL_PARSER_INVALID_SECOND = 774,
        JSMSG_TEMPORAL_PARSER_INVALID_LEAPSECOND = 775,
        JSMSG_TEMPORAL_PARSER_BRACKET_BEFORE_TIMEZONE = 776,
        JSMSG_TEMPORAL_PARSER_BRACKET_AFTER_TIMEZONE = 777,
        JSMSG_TEMPORAL_PARSER_MISSING_TIMEZONE = 778,
        JSMSG_TEMPORAL_PARSER_MISSING_TIMEZONE_NAME = 779,
        JSMSG_TEMPORAL_PARSER_UNEXPECTED_CHARACTERS_AT_END = 780,
        JSMSG_TEMPORAL_PARSER_MISSING_DURATION_DESIGNATOR = 781,
        JSMSG_TEMPORAL_PARSER_MISSING_TIME_DESIGNATOR = 782,
        JSMSG_TEMPORAL_PARSER_MISSING_DURATION_DIGITS = 783,
        JSMSG_TEMPORAL_PARSER_MISSING_DURATION_UNIT_DESIGNATOR = 784,
        JSMSG_TEMPORAL_PARSER_INVALID_DURATION_MINUTES = 785,
        JSMSG_TEMPORAL_PARSER_INVALID_DURATION_SECONDS = 786,
        JSMSG_TEMPORAL_PARSER_INVALID_ANNOTATION_KEY = 787,
        JSMSG_TEMPORAL_PARSER_INVALID_ANNOTATION_VALUE = 788,
        JSMSG_TEMPORAL_PARSER_BRACKET_BEFORE_ANNOTATION = 789,
        JSMSG_TEMPORAL_PARSER_BRACKET_AFTER_ANNOTATION = 790,
        JSMSG_TEMPORAL_PARSER_ASSIGNMENT_IN_ANNOTATION = 791,
        JSMSG_TEMPORAL_PARSER_INVALID_CRITICAL_ANNOTATION = 792,
        JSMSG_TEMPORAL_PARSER_MISSING_DATE_TIME_SEPARATOR = 793,
        JSMSG_TEMPORAL_PARSER_AMBIGUOUS_TIME_MONTH_DAY = 794,
        JSMSG_TEMPORAL_PARSER_AMBIGUOUS_TIME_YEAR_MONTH = 795,
        JSMSG_TEMPORAL_PARSER_INVALID_UTC_DESIGNATOR = 796,
        JSMSG_TEMPORAL_PARSER_INVALID_UTC_DESIGNATOR_WITHOUT_NAME = 797,
        JSMSG_TEMPORAL_PARSER_MONTH_DAY_CALENDAR_NOT_ISO8601 = 798,
        JSMSG_TEMPORAL_PARSER_YEAR_MONTH_CALENDAR_NOT_ISO8601 = 799,
        JSMSG_TEMPORAL_PARSER_INVALID_SUBMINUTE_TIMEZONE = 800,
        JSMSG_TEMPORAL_PARSER_INCONSISTENT_DATE_SEPARATOR = 801,
        JSMSG_TEMPORAL_PARSER_INCONSISTENT_TIME_SEPARATOR = 802,
        JSMSG_TEMPORAL_PARSER_EMPTY_STRING = 803,
        JSMSG_ERROR_WAS_SUPPRESSED = 804,
        JSMSG_DISPOSABLE_STACK_DISPOSED = 805,
        JSMSG_ITERATOR_RANGE_INVALID_START = 806,
        JSMSG_ITERATOR_RANGE_INVALID_START_RANGEERR = 807,
        JSMSG_ITERATOR_RANGE_INVALID_END_RANGEERR = 808,
        JSMSG_ITERATOR_RANGE_INVALID_END = 809,
        JSMSG_ITERATOR_RANGE_START_INFINITY = 810,
        JSMSG_ITERATOR_RANGE_STEP_NAN = 811,
        JSMSG_ITERATOR_RANGE_STEP_NOT_NUMBER = 812,
        JSMSG_ITERATOR_RANGE_STEP_NOT_FINITE = 813,
        JSMSG_ITERATOR_RANGE_STEP_ZERO = 814,
        JSMSG_ITERATOR_RANGE_INVALID_STEP = 815,
        JSMSG_ITERATOR_RANGE_STEP_NOT_BIGINT = 816,
        JSMSG_SUMPRECISE_TOO_MANY_VALUES = 817,
        JSMSG_SUMPRECISE_EXPECTED_NUMBER = 818,
        JSErr_Limit = 819,
    }
    pub unsafe fn JS_NewObjectWithoutMetadata(
        cx: *mut root::JSContext,
        clasp: *const root::JSClass,
        proto: root::JS::Handle<*mut root::JSObject>,
    ) -> *mut root::JSObject {
        todo!("JS_NewObjectWithoutMetadata")
    }
    pub unsafe fn JS_IsDeadWrapper(obj: *mut root::JSObject) -> bool {
        todo!("JS_IsDeadWrapper")
    }
    pub unsafe fn JS_InitializePropertiesFromCompatibleNativeObject(
        cx: *mut root::JSContext,
        dst: root::JS::HandleObject,
        src: root::JS::HandleObject,
    ) -> bool {
        todo!("JS_InitializePropertiesFromCompatibleNativeObject")
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSFunctionSpecWithHelp {
        pub name: *const ::std::os::raw::c_char,
        pub call: root::JSNative,
        pub nargs: u16,
        pub flags: u16,
        pub jitInfo: *const root::JSJitInfo,
        pub usage: *const ::std::os::raw::c_char,
        pub help: *const ::std::os::raw::c_char,
    }
    pub mod glue {
        #[allow(unused_imports)]
        use self::super::super::root;
        pub unsafe fn JS_Init() -> bool {
            todo!("JS_Init")
        }
        pub unsafe fn JS_NewRealmOptions() -> *mut root::JS::RealmOptions {
            todo!("JS_NewRealmOptions")
        }
        pub unsafe fn DeleteRealmOptions(options: *mut root::JS::RealmOptions) {
            todo!("DeleteRealmOptions")
        }
        pub unsafe fn DeleteOwningCompileOptions(
            opts: *mut root::JS::OwningCompileOptions,
        ) {
            todo!("DeleteOwningCompileOptions")
        }
        pub unsafe fn JS_CallArgsFromVp(
            argc: ::std::os::raw::c_uint,
            vp: *mut root::JS::Value,
        ) -> root::JS::CallArgs {
            todo!("JS_CallArgsFromVp")
        }
        pub unsafe fn JS_StackCapture_AllFrames(capture: *mut root::JS::StackCapture) {
            todo!("JS_StackCapture_AllFrames")
        }
        pub unsafe fn JS_StackCapture_MaxFrames(
            max: u32,
            capture: *mut root::JS::StackCapture,
        ) {
            todo!("JS_StackCapture_MaxFrames")
        }
        pub unsafe fn GetLinearStringLength(s: *mut root::JSLinearString) -> usize {
            todo!("GetLinearStringLength")
        }
        pub unsafe fn GetLinearStringCharAt(
            s: *mut root::JSLinearString,
            idx: usize,
        ) -> u16 {
            todo!("GetLinearStringCharAt")
        }
        pub unsafe fn AtomToLinearString(
            atom: *mut root::JSAtom,
        ) -> *mut root::JSLinearString {
            todo!("AtomToLinearString")
        }
        pub unsafe fn NewExternalArrayBuffer(
            cx: *mut root::JSContext,
            nbytes: usize,
            contents: *mut ::std::os::raw::c_void,
            freeFunc: root::JS::BufferContentsFreeFunc,
            freeUserData: *mut ::std::os::raw::c_void,
        ) -> *mut root::JSObject {
            todo!("NewExternalArrayBuffer")
        }
        pub unsafe fn NewArrayBufferWithContents(
            cx: *mut root::JSContext,
            nbytes: usize,
            contents: *mut ::std::os::raw::c_void,
        ) -> *mut root::JSObject {
            todo!("NewArrayBufferWithContents")
        }
        pub unsafe fn JS_ForOfIteratorInit(
            iterator: *mut root::JS::ForOfIterator,
            iterable: root::JS::HandleValue,
            nonIterableBehavior: root::JS::ForOfIterator_NonIterableBehavior,
        ) -> bool {
            todo!("JS_ForOfIteratorInit")
        }
        pub unsafe fn JS_ForOfIteratorNext(
            iterator: *mut root::JS::ForOfIterator,
            val: root::JS::MutableHandleValue,
            done: *mut bool,
        ) -> bool {
            todo!("JS_ForOfIteratorNext")
        }
        pub unsafe fn JS_ForOfIteratorValueIsIterable(
            iterator: *const root::JS::ForOfIterator,
        ) -> bool {
            todo!("JS_ForOfIteratorValueIsIterable")
        }
        pub unsafe fn JS_ValueSetBoolean(value: *mut root::JS::Value, x: bool) {
            todo!("JS_ValueSetBoolean")
        }
        pub unsafe fn JS_ValueIsBoolean(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsBoolean")
        }
        pub unsafe fn JS_ValueToBoolean(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueToBoolean")
        }
        pub unsafe fn JS_ValueSetDouble(value: *mut root::JS::Value, x: f64) {
            todo!("JS_ValueSetDouble")
        }
        pub unsafe fn JS_ValueIsDouble(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsDouble")
        }
        pub unsafe fn JS_ValueToDouble(value: *const root::JS::Value) -> f64 {
            todo!("JS_ValueToDouble")
        }
        pub unsafe fn JS_ValueSetInt32(value: *mut root::JS::Value, x: i32) {
            todo!("JS_ValueSetInt32")
        }
        pub unsafe fn JS_ValueIsInt32(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsInt32")
        }
        pub unsafe fn JS_ValueToInt32(value: *const root::JS::Value) -> i32 {
            todo!("JS_ValueToInt32")
        }
        pub unsafe fn JS_ValueIsNumber(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsNumber")
        }
        pub unsafe fn JS_ValueToNumber(value: *const root::JS::Value) -> f64 {
            todo!("JS_ValueToNumber")
        }
        pub unsafe fn JS_ValueSetNull(value: *mut root::JS::Value) {
            todo!("JS_ValueSetNull")
        }
        pub unsafe fn JS_ValueIsNull(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsNull")
        }
        pub unsafe fn JS_ValueIsUndefined(value: *const root::JS::Value) -> bool {
            todo!("JS_ValueIsUndefined")
        }
        pub unsafe fn JS_GetOwnPropertyDescriptorById(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            desc: root::JS::MutableHandle<root::JS::PropertyDescriptor>,
            isNone: *mut bool,
        ) -> bool {
            todo!("JS_GetOwnPropertyDescriptorById")
        }
        pub unsafe fn JS_GetPropertyDescriptorById(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            desc: root::JS::MutableHandle<root::JS::PropertyDescriptor>,
            holder: root::JS::MutableHandleObject,
            isNone: *mut bool,
        ) -> bool {
            todo!("JS_GetPropertyDescriptorById")
        }
        pub unsafe fn SetPropertyIgnoringNamedGetter(
            cx: *mut root::JSContext,
            obj: root::JS::HandleObject,
            id: root::JS::HandleId,
            v: root::JS::HandleValue,
            receiver: root::JS::HandleValue,
            ownDesc: *const root::JS::Handle<root::JS::PropertyDescriptor>,
            result: *mut root::JS::ObjectOpResult,
        ) -> bool {
            todo!("SetPropertyIgnoringNamedGetter")
        }
        pub unsafe fn NewEnvironmentChain(
            cx: *mut root::JSContext,
            supportUnscopables: root::JS::SupportUnscopables,
        ) -> *mut root::JS::EnvironmentChain {
            todo!("NewEnvironmentChain")
        }
        pub unsafe fn DeleteEnvironmentChain(chain: *mut root::JS::EnvironmentChain) {
            todo!("DeleteEnvironmentChain")
        }
        pub unsafe fn AppendToEnvironmentChain(
            chain: *mut root::JS::EnvironmentChain,
            obj: *mut root::JSObject,
        ) -> bool {
            todo!("AppendToEnvironmentChain")
        }
    }
    #[repr(C)]
    #[derive(Debug, Copy, Clone, PartialEq)]
    pub struct JSJitMethodCallArgs {
        pub argv_: *mut root::JS::Value,
        pub argc_: ::std::os::raw::c_uint,
        pub _bitfield_align_1: [u8; 0],
        pub _bitfield_1: root::__BindgenBitfieldUnit<[u8; 1usize]>,
        pub __bindgen_padding_0: [u8; 3usize],
    }
    impl JSJitMethodCallArgs {
        #[inline]
        pub fn constructing_(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(0usize, 1u8) as u8) }
        }
        #[inline]
        pub fn ignoresReturnValue_(&self) -> bool {
            unsafe { ::std::mem::transmute(self._bitfield_1.get(1usize, 1u8) as u8) }
        }
        #[inline]
        pub fn new_bitfield_1(
            constructing_: bool,
            ignoresReturnValue_: bool,
        ) -> root::__BindgenBitfieldUnit<[u8; 1usize]> {
            let mut __bindgen_bitfield_unit: root::__BindgenBitfieldUnit<[u8; 1usize]> = Default::default();
            __bindgen_bitfield_unit
                .set(
                    0usize,
                    1u8,
                    {
                        let constructing_: u8 = unsafe {
                            ::std::mem::transmute(constructing_)
                        };
                        constructing_ as u64
                    },
                );
            __bindgen_bitfield_unit
                .set(
                    1usize,
                    1u8,
                    {
                        let ignoresReturnValue_: u8 = unsafe {
                            ::std::mem::transmute(ignoresReturnValue_)
                        };
                        ignoresReturnValue_ as u64
                    },
                );
            __bindgen_bitfield_unit
        }
    }
}
