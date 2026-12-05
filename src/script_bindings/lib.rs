/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Register the linter `crown`, which is the Servo-specific linter for the script crate.

pub mod assert;
pub mod buffer_source;
pub mod callback;
pub mod cell;
mod constant;
mod constructor;
pub mod conversions;
pub mod dom;
// `match_domstring_ascii!` is used by bare name in other modules of the crate.
#[macro_use]
pub mod domstring;
pub mod error;
mod finalize;
mod guard;
mod import;
pub mod inheritance;
mod init;
pub mod interface;
pub mod interfaces;
pub mod iterable;
pub mod js;
pub mod like;
mod lock;
mod mem;
mod namespace;
pub mod num;
pub mod observablearray;
pub mod permanent_root;
pub mod principals;
pub mod proxyhandler;
pub mod realms;
pub mod record;
pub mod refcounted;
pub mod reflector;
pub mod root;
pub mod routed_promise;
pub mod script_runtime;
pub mod serializable;
pub mod settings_stack;
pub mod str;
pub mod structuredclone;
// `task!` is used by bare name in other modules of the crate.
#[macro_use]
pub mod tasks;
pub mod trace;
pub mod traits;
pub mod utils;
pub mod weakref;
pub mod wrap;

#[allow(non_snake_case, unsafe_op_in_unsafe_fn)]
pub mod codegen {
    pub mod Globals {
        include!(concat!(env!("OUT_DIR"), "/script_bindings/Globals.rs"));
    }
    #[allow(unused_imports, clippy::enum_variant_names)]
    pub mod InheritTypes {
        include!(concat!(env!("OUT_DIR"), "/script_bindings/InheritTypes.rs"));
    }
    #[allow(clippy::upper_case_acronyms)]
    pub mod PrototypeList {
        include!(concat!(
            env!("OUT_DIR"),
            "/script_bindings/PrototypeList.rs"
        ));
    }
    pub(crate) mod DomTypes {
        include!(concat!(env!("OUT_DIR"), "/script_bindings/DomTypes.rs"));
    }
    #[allow(
        clippy::extra_unused_type_parameters,
        clippy::missing_safety_doc,
        clippy::result_unit_err
    )]
    pub mod GenericBindings {
        include!(concat!(env!("OUT_DIR"), "/script_bindings/Bindings/mod.rs"));
    }
    #[allow(
        non_camel_case_types,
        unused_imports,
        unused_variables,
        clippy::large_enum_variant,
        clippy::upper_case_acronyms,
        clippy::enum_variant_names
    )]
    pub mod GenericUnionTypes {
        include!(concat!(
            env!("OUT_DIR"),
            "/script_bindings/GenericUnionTypes.rs"
        ));
    }
    pub mod RegisterBindings {
        include!(concat!(
            env!("OUT_DIR"),
            "/script_bindings/RegisterBindings.rs"
        ));
    }
}

// These trait exports are public, because they are used in the DOM bindings.
// Since they are used in derive macros,
// it is useful that they are accessible at the root of the crate.
pub(crate) use ::js::gc::Traceable as JSTraceable;

pub use crate::script_bindings::codegen::DomTypes::DomTypes;
pub(crate) use crate::script_bindings::reflector::{DomObject, MutDomObject, Reflector};
pub(crate) use crate::script_bindings::trace::CustomTraceable;
#[doc(hidden)]
#[allow(unused_imports)]
pub use crate::{cformat, match_domstring_ascii, match_domstring_ascii_inner, task};
