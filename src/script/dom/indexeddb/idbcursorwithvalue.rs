/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use js::rust::MutableHandleValue;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::IDBCursorBinding::IDBCursorDirection;
use crate::script::dom::bindings::codegen::Bindings::IDBCursorWithValueBinding::IDBCursorWithValueMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::indexeddb::idbcursor::{IDBCursor, ObjectStoreOrIndex};
use crate::script::dom::indexeddb::idbtransaction::IDBTransaction;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::storage_traits::indexeddb::IndexedDBKeyRange;

#[dom_struct]
pub(crate) struct IDBCursorWithValue {
    cursor: IDBCursor,
}

impl IDBCursorWithValue {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn new_inherited(
        transaction: &IDBTransaction,
        direction: IDBCursorDirection,
        got_value: bool,
        source: ObjectStoreOrIndex,
        range: IndexedDBKeyRange,
        key_only: bool,
    ) -> IDBCursorWithValue {
        IDBCursorWithValue {
            cursor: IDBCursor::new_inherited(
                transaction,
                direction,
                got_value,
                source,
                range,
                key_only,
            ),
        }
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        transaction: &IDBTransaction,
        direction: IDBCursorDirection,
        got_value: bool,
        source: ObjectStoreOrIndex,
        range: IndexedDBKeyRange,
        key_only: bool,
    ) -> DomRoot<IDBCursorWithValue> {
        reflect_dom_object(
            cx,
            Box::new(IDBCursorWithValue::new_inherited(
                transaction,
                direction,
                got_value,
                source,
                range,
                key_only,
            )),
            global,
        )
    }
}

impl IDBCursorWithValueMethods<crate::script::DomTypeHolder> for IDBCursorWithValue {
    /// <https://www.w3.org/TR/IndexedDB-3/#dom-idbcursorwithvalue-value>
    fn Value(&self, _cx: &mut JSContext, value: MutableHandleValue) {
        self.cursor.value(value);
    }
}
