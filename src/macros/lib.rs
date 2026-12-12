/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The procedural macros of the Satellite web engine. Each module is one of the
//! former proc-macro crates; a proc macro must be defined at the crate root, so
//! the root holds a thin wrapper for each.

#![recursion_limit = "128"]

use proc_macro::TokenStream;
use synstructure::decl_derive;

#[path = "../config/macro/lib.rs"]
mod config_macro;
#[path = "../deny_public_fields/lib.rs"]
mod deny_public_fields;
#[path = "../dom_struct/lib.rs"]
mod dom_struct;
#[path = "../jstraceable_derive/lib.rs"]
mod jstraceable_derive;
#[path = "malloc_size_of_derive.rs"]
mod malloc_size_of_derive;
#[path = "../media/servo-media-derive/lib.rs"]
mod media_derive;
#[path = "../servo_tracing/lib.rs"]
mod tracing_attrs;

decl_derive!([ServoPreferences] => config_macro::servo_preferences_derive);

decl_derive!([DenyPublicFields] => deny_public_fields::deny_public_fields_derive);

decl_derive!([MallocSizeOf, attributes(ignore_malloc_size_of, conditional_malloc_size_of)] =>
/// Implements `crate::malloc_size_of::MallocSizeOf`. Fields marked
/// `#[ignore_malloc_size_of = "reason"]` are skipped, and fields marked
/// `#[conditional_malloc_size_of]` are measured with `MallocConditionalSizeOf`.
malloc_size_of_derive::malloc_size_of_derive);

decl_derive!([JSTraceable, attributes(no_trace, custom_trace)] =>
/// Implements `JSTraceable` on structs and enums
///
/// Example:
/// ```ignore
/// #[derive(JSTraceable)]
/// struct S {
///   js_managed: JSManagedType,
///   #[no_trace]
///   non_js: NonJSManagedType,
///   #[custom_trace] // Extern type implements CustomTraceable that is in servo => no problem with orphan rules
///   extern_managed_type: Extern<JSManagedType>,
/// }
/// ```
///
/// creates:
///
/// ```ignore
/// unsafe impl JSTraceable for S {
///     #[inline]
///     unsafe fn trace(&self, tracer: *mut js::jsapi::JSTracer) {
///         match *self {
///             S {
///                 js_managed: ref __binding_0,
///                 non_js: ref __binding_1,
///                 extern_managed_type: ref __binding_2,
///             } => {
///                 {
///                     __binding_0.trace(tracer);
///                 }
///                 {
///                     // __binding_1 is not traceable so we do not need to trace it
///                 }
///                 {
///                     <crate::dom::bindings::trace::CustomTraceable>::trace(__binding_2, tracer);
///                 }
///             },
///         }
///     }
/// }
/// ```
///
/// In cases where there is a need to make type (empty) traceable (`HashMap<NoTraceable, Traceable>`),
/// NoTrace wrapper can be used, because it implements empty traceble:
/// ```ignore
/// unsafe impl<T> JSTraceable for NoTrace<T> {
///     unsafe fn trace(&self, _: *mut ::js::jsapi::JSTracer) { /* nop */}
/// }
/// ```
///
/// ## SAFETY
/// Puting `#[no_trace]` on fields is safe if there are no types that are JS managed in that field.
/// `#[no_trace]` should NOT be put on field that does implement (non-empty) `JSTraceable` (is JS managed).
/// There are safeguards in place to prevent such mistakes. Example error:
///
/// ```console
/// error[E0282]: type annotations needed
/// |
/// | #[derive(JSTraceable, MallocSizeOf)]
/// |          ^^^^^^^^^^^ cannot infer type of the type parameter `Self` declared on the trait `NoTraceOnJSTraceable`
/// |
/// = note: this error originates in the derive macro `JSTraceable`
/// ```
///
/// If you can assure that type has empty JSTraceable impl, you can bypass guards, providing your reasoning:
/// ```ignore
/// #[derive(JSTraceable)]
/// struct S {
///   #[no_trace = "Safe because both u32 and u64 are empty traceable"]
///   field: HashMap<u32, u64>,
/// }
/// ```
jstraceable_derive::js_traceable_derive);

#[proc_macro_attribute]
pub fn dom_struct(args: TokenStream, input: TokenStream) -> TokenStream {
    dom_struct::dom_struct(args, input)
}

#[proc_macro_derive(AudioScheduledSourceNode)]
pub fn audio_scheduled_source_node(input: TokenStream) -> TokenStream {
    media_derive::audio_scheduled_source_node(input)
}

#[proc_macro_derive(AudioNodeCommon)]
pub fn channel_info(input: TokenStream) -> TokenStream {
    media_derive::channel_info(input)
}

/// Instruments a function with some sane defaults by automatically:
///  - setting the attribute behind the "tracing" flag
///  - adding `servo_profiling = true` in the `tracing::instrument(fields(...))` argument.
///  - setting `level = "trace"` if it is not given.
///
/// This macro assumes the consuming crate has a `tracing` feature flag.
///
/// We need to be able to set the following
/// ```ignore
/// #[cfg_attr(
///         feature = "tracing",
///         tracing::instrument(
///             name = "MyCustomName",
///             skip_all,
///             fields(servo_profiling = true),
///             level = "trace",
///         )
///     )]
/// fn my_fn() { /* .... */ }
/// ```
/// from a simpler macro, such as:
///
/// ```ignore
/// #[satellite_macros::instrument(name = "MyCustomName", skip_all)]
/// fn my_fn() { /* .... */ }
/// ```
#[proc_macro_attribute]
pub fn instrument(attr: TokenStream, item: TokenStream) -> TokenStream {
    tracing_attrs::instrument(attr, item)
}

/// This is only useful for `#[satellite_macros::instrument_all]` and has no
/// functionality except in that context.`
#[proc_macro_attribute]
pub fn skip(attr: TokenStream, item: TokenStream) -> TokenStream {
    tracing_attrs::skip(attr, item)
}

/// Instruments a whole impl block with the default servo tracing.
/// See the documentation for `#[satellite_macros::instrument]`.
/// If you want special treatment of a specific function you can override it
/// with the normal tracing macro
/// ```ignore
/// struct Foo {}
/// #[satellite_macros::instrument_all(skip_all))]
/// impl Foo {
///     fn bar(&self) {}
///
///     #[satellite_macros::instrument(name="Do baz")]
///     fn baz(&self) {}
///
///     fn bazz(&self) {}
/// }
/// ```
#[proc_macro_attribute]
pub fn instrument_all(attr: TokenStream, item: TokenStream) -> TokenStream {
    tracing_attrs::instrument_all(attr, item)
}
