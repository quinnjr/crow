/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::FileSystemBinding::FileSystemMethods;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::bindings::str::USVString;
use crate::script::dom::filesystemdirectoryentry::FileSystemDirectoryEntry;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct FileSystem {
    reflector_: Reflector,
    name: USVString,
    root: Dom<FileSystemDirectoryEntry>,
}

impl FileSystem {
    fn new_inherited(name: USVString, root: &FileSystemDirectoryEntry) -> FileSystem {
        FileSystem {
            reflector_: Reflector::new(),
            name,
            root: Dom::from_ref(root),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        name: USVString,
        root: &FileSystemDirectoryEntry,
    ) -> DomRoot<FileSystem> {
        reflect_dom_object(cx, Box::new(FileSystem::new_inherited(name, root)), global)
    }

    pub(crate) fn root(&self) -> DomRoot<FileSystemDirectoryEntry> {
        DomRoot::from_ref(&self.root)
    }
}

impl FileSystemMethods<crate::script::DomTypeHolder> for FileSystem {
    /// <https://wicg.github.io/entries-api/#dom-filesystem-name>
    fn Name(&self) -> USVString {
        self.name.clone()
    }

    /// <https://wicg.github.io/entries-api/#dom-filesystem-root>
    fn Root(&self) -> DomRoot<FileSystemDirectoryEntry> {
        self.root()
    }
}
