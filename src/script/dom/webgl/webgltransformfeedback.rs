/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::canvas_traits::webgl::{WebGLCommand, webgl_channel};
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::{DomRoot, MutNullableDom};
use crate::script::dom::webgl::webglbuffer::WebGLBuffer;
use crate::script::dom::webgl::webglobject::WebGLObject;
use crate::script::dom::webgl::webglrenderingcontext::{Operation, WebGLRenderingContext};
use crate::script::dom::webglrenderingcontext::capture_webgl_backtrace;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::script_bindings::weakref::WeakRef;

#[derive(JSTraceable, MallocSizeOf)]
struct DroppableWebGLTransformFeedback {
    context: WeakRef<WebGLRenderingContext>,
    id: u32,
    marked_for_deletion: Cell<bool>,
    /// The buffers bound to the object, parallel to its indexed bindings, to
    /// release them when it is deleted or dropped, as vertex array objects
    /// do theirs.
    indexed_buffers: RefCell<Box<[Option<WeakRef<WebGLBuffer>>]>>,
}

impl DroppableWebGLTransformFeedback {
    fn send_with_fallibility(&self, command: WebGLCommand, fallibility: Operation) {
        if let Some(root) = self.context.root() {
            let result = root.sender().send(command, capture_webgl_backtrace());
            if matches!(fallibility, Operation::Infallible) {
                result.expect("Operation failed");
            }
        }
    }

    fn delete(&self, operation_fallibility: Operation) {
        if self.is_valid() && self.id() != 0 {
            self.marked_for_deletion.set(true);
            self.send_with_fallibility(
                WebGLCommand::DeleteTransformFeedback(self.id()),
                operation_fallibility,
            );
            // Deleting the object detaches the buffers bound to it.
            for buffer in self.indexed_buffers.borrow_mut().iter_mut() {
                if let Some(buffer) = buffer.take().as_ref().and_then(WeakRef::root) {
                    buffer.decrement_attached_counter(operation_fallibility);
                }
            }
        }
    }

    fn id(&self) -> u32 {
        self.id
    }

    fn is_valid(&self) -> bool {
        !self.marked_for_deletion.get()
    }
}

impl Drop for DroppableWebGLTransformFeedback {
    fn drop(&mut self) {
        self.delete(Operation::Fallible);
    }
}

/// A buffer bound at an index of a binding point, and the range of it bound.
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
#[derive(JSTraceable, MallocSizeOf)]
pub(crate) struct IndexedBinding {
    pub(crate) buffer: MutNullableDom<WebGLBuffer>,
    pub(crate) start: Cell<i64>,
    pub(crate) size: Cell<i64>,
}

impl IndexedBinding {
    pub(crate) fn new() -> IndexedBinding {
        IndexedBinding {
            buffer: MutNullableDom::new(None),
            start: Cell::new(0),
            size: Cell::new(0),
        }
    }
}

#[dom_struct]
pub(crate) struct WebGLTransformFeedback {
    webgl_object: WebGLObject,
    has_been_bound: Cell<bool>,
    is_active: Cell<bool>,
    is_paused: Cell<bool>,
    /// The buffers bound at each `TRANSFORM_FEEDBACK_BUFFER` index, which GL
    /// keeps for each transform feedback object.
    indexed_buffer_bindings: Box<[IndexedBinding]>,
    droppable: DroppableWebGLTransformFeedback,
}

impl WebGLTransformFeedback {
    fn new_inherited(context: &WebGLRenderingContext, id: u32) -> Self {
        Self {
            webgl_object: WebGLObject::new_inherited(context),
            has_been_bound: Cell::new(false),
            is_active: Cell::new(false),
            is_paused: Cell::new(false),
            indexed_buffer_bindings: (0..context.limits().max_transform_feedback_separate_attribs)
                .map(|_| IndexedBinding::new())
                .collect(),
            droppable: DroppableWebGLTransformFeedback {
                context: WeakRef::new(context),
                id,
                marked_for_deletion: Cell::new(false),
                indexed_buffers: RefCell::new(
                    (0..context.limits().max_transform_feedback_separate_attribs)
                        .map(|_| None)
                        .collect(),
                ),
            },
        }
    }

    /// A new transform feedback object, or `None` if GL could not make one.
    /// GL reports that as object 0, which is the default object, and an object
    /// for it would be the default under another name.
    pub(crate) fn maybe_new(
        cx: &mut JSContext,
        context: &WebGLRenderingContext,
    ) -> Option<DomRoot<Self>> {
        let (sender, receiver) = webgl_channel().unwrap();
        context.send_command(WebGLCommand::CreateTransformFeedback(sender));
        // The WebGL thread may be gone.
        let Ok(id) = receiver.recv() else {
            return None;
        };
        if id == 0 {
            return None;
        }

        Some(reflect_dom_object(
            cx,
            Box::new(WebGLTransformFeedback::new_inherited(context, id)),
            &*context.global(),
        ))
    }

    /// The default transform feedback object, which is bound when no other is:
    /// GL's object 0, which cannot be deleted.
    pub(crate) fn new_default(
        cx: &mut JSContext,
        context: &WebGLRenderingContext,
    ) -> DomRoot<Self> {
        let default = reflect_dom_object(
            cx,
            Box::new(WebGLTransformFeedback::new_inherited(context, 0)),
            &*context.global(),
        );
        default.has_been_bound.set(true);
        default
    }

    pub(crate) fn is_default(&self) -> bool {
        self.id() == 0
    }
}

impl WebGLTransformFeedback {
    pub(crate) fn bind(&self, context: &WebGLRenderingContext, target: u32) {
        context.send_command(WebGLCommand::BindTransformFeedback(target, self.id()));
        self.has_been_bound.set(true);
    }

    pub(crate) fn begin(&self, context: &WebGLRenderingContext, primitive_mode: u32) {
        if self.has_been_bound.get() && !self.is_active() {
            context.send_command(WebGLCommand::BeginTransformFeedback(primitive_mode));
            self.set_active(true);
        }
    }

    pub(crate) fn end(&self, context: &WebGLRenderingContext) {
        if self.has_been_bound.get() && self.is_active() {
            if self.is_paused() {
                context.send_command(WebGLCommand::ResumeTransformFeedback());
            }
            context.send_command(WebGLCommand::EndTransformFeedback());
            // Ending also ends a pause, so a later `begin` starts unpaused.
            self.set_pause(false);
            self.set_active(false);
        }
    }

    pub(crate) fn resume(&self, context: &WebGLRenderingContext) {
        if self.is_active() && self.is_paused() {
            context.send_command(WebGLCommand::ResumeTransformFeedback());
            self.set_pause(false);
        }
    }

    pub(crate) fn pause(&self, context: &WebGLRenderingContext) {
        if self.is_active() && !self.is_paused() {
            context.send_command(WebGLCommand::PauseTransformFeedback());
            self.set_pause(true);
        }
    }

    pub(crate) fn id(&self) -> u32 {
        self.droppable.id()
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.droppable.is_valid()
    }

    pub(crate) fn is_active(&self) -> bool {
        self.is_active.get()
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.is_paused.get()
    }

    pub(crate) fn delete(&self, operation_fallibility: Operation) {
        // This releases the buffers bound to the object.
        self.droppable.delete(operation_fallibility);
        for binding in self.indexed_buffer_bindings.iter() {
            binding.buffer.set(None);
        }
    }

    /// Record the buffers now in the indexed bindings for releasing when
    /// the object is deleted or dropped. Call after changing them.
    pub(crate) fn note_indexed_buffers(&self) {
        let mut buffers = self.droppable.indexed_buffers.borrow_mut();
        for (binding, buffer) in self.indexed_buffer_bindings.iter().zip(buffers.iter_mut()) {
            *buffer = binding.buffer.get().as_deref().map(WeakRef::new);
        }
    }

    pub(crate) fn indexed_buffer_bindings(&self) -> &[IndexedBinding] {
        &self.indexed_buffer_bindings
    }

    pub(crate) fn set_active(&self, value: bool) {
        if self.is_valid() && self.has_been_bound.get() {
            self.is_active.set(value);
        }
    }

    pub(crate) fn set_pause(&self, value: bool) {
        if self.is_valid() && self.is_active() {
            self.is_paused.set(value);
        }
    }
}
