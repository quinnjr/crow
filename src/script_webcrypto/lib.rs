/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Register the linter `crown`, which is the Servo-specific linter for the script crate.

pub mod crypto;
#[cfg(feature = "subtlecrypto")]
pub mod cryptokey;
#[cfg(feature = "subtlecrypto")]
pub mod subtlecrypto;
pub mod traits;

// Reexports
pub(crate) mod dom {
    pub(crate) mod types {}
    pub(crate) mod bindings {
        pub(crate) use crate::script_bindings::*;
    }
}

/// Generated JS-Rust bindings.
#[expect(non_snake_case)]
pub(crate) mod codegen {
    #[expect(unused)]
    pub(crate) mod Bindings {
        pub(crate) mod import {
            pub(crate) use std::ptr;

            pub(crate) use crate::script_bindings::DomTypes;
            pub(crate) use crate::script_bindings::codegen::PrototypeList;
            pub(crate) use crate::script_bindings::conversions::IDLInterface;
            pub(crate) use crate::script_bindings::reflector::Reflector;
            pub(crate) use crate::script_bindings::utils::DOMClass;
            pub(crate) use crate::script_webcrypto::traits::Equivalence;
        }

        pub(crate) mod CryptoBinding {
            use crate::script_webcrypto::codegen::Bindings::import::*;
            use crate::script_webcrypto::crypto::Crypto;
            include!(concat!(
                env!("OUT_DIR"),
                "/script_webcrypto/ConcreteBindings/CryptoBinding.rs"
            ));
        }
        #[cfg(feature = "subtlecrypto")]
        pub(crate) mod CryptoKeyBinding {
            use crate::script_webcrypto::codegen::Bindings::import::*;
            use crate::script_webcrypto::cryptokey::CryptoKey;
            include!(concat!(
                env!("OUT_DIR"),
                "/script_webcrypto/ConcreteBindings/CryptoKeyBinding.rs"
            ));
        }
        #[cfg(feature = "subtlecrypto")]
        pub(crate) mod SubtleCryptoBinding {
            use crate::script_webcrypto::codegen::Bindings::import::*;
            use crate::script_webcrypto::subtlecrypto::SubtleCrypto;
            include!(concat!(
                env!("OUT_DIR"),
                "/script_webcrypto/ConcreteBindings/SubtleCryptoBinding.rs"
            ));
        }
    }
}
