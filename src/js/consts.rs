/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

pub const default_heapsize: u32 = 32_u32 * 1024_u32 * 1024_u32;

pub use crate::jsapi::{
    JSCLASS_GLOBAL_SLOT_COUNT, JSCLASS_HIGH_FLAGS_SHIFT, JSCLASS_IS_DOMJSCLASS, JSCLASS_IS_GLOBAL,
    JSCLASS_IS_PROXY, JSCLASS_RESERVED_SLOTS_MASK, JSCLASS_USERBIT1,
};
