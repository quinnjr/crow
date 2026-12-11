/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use html5ever::LocalName;
use js::context::JSContext;
use style::attr::AttrValue;

use crate::script::dom::bindings::inheritance::{
    Castable, DocumentFragmentTypeId, ElementTypeId, HTMLElementTypeId, HTMLMediaElementTypeId,
    NodeTypeId, SVGElementTypeId, SVGGeometryElementTypeId, SVGGradientElementTypeId,
    SVGGraphicsElementTypeId, SVGTextContentElementTypeId, SVGTextPositioningElementTypeId,
};
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::document::Document;
use crate::script::dom::documentfragment::DocumentFragment;
use crate::script::dom::element::attributes::storage::AttrRef;
use crate::script::dom::element::{AttributeMutation, Element};
use crate::script::dom::event::Event;
use crate::script::dom::html::form_controls::htmlinputelement::HTMLInputElement;
use crate::script::dom::html::htmlanchorelement::HTMLAnchorElement;
use crate::script::dom::html::htmlareaelement::HTMLAreaElement;
use crate::script::dom::html::htmlbaseelement::HTMLBaseElement;
use crate::script::dom::html::htmlbodyelement::HTMLBodyElement;
use crate::script::dom::html::htmlbuttonelement::HTMLButtonElement;
use crate::script::dom::html::htmlcanvaselement::HTMLCanvasElement;
use crate::script::dom::html::htmldetailselement::HTMLDetailsElement;
use crate::script::dom::html::htmlelement::HTMLElement;
use crate::script::dom::html::htmlembedelement::HTMLEmbedElement;
use crate::script::dom::html::htmlfieldsetelement::HTMLFieldSetElement;
use crate::script::dom::html::htmlfontelement::HTMLFontElement;
use crate::script::dom::html::htmlformelement::HTMLFormElement;
use crate::script::dom::html::htmlheadelement::HTMLHeadElement;
use crate::script::dom::html::htmlhrelement::HTMLHRElement;
use crate::script::dom::html::htmliframeelement::HTMLIFrameElement;
use crate::script::dom::html::htmlimageelement::HTMLImageElement;
use crate::script::dom::html::htmllabelelement::HTMLLabelElement;
use crate::script::dom::html::htmllielement::HTMLLIElement;
use crate::script::dom::html::htmllinkelement::HTMLLinkElement;
use crate::script::dom::html::htmlmarqueeelement::HTMLMarqueeElement;
use crate::script::dom::html::htmlmediaelement::HTMLMediaElement;
use crate::script::dom::html::htmlmetaelement::HTMLMetaElement;
use crate::script::dom::html::htmlmeterelement::HTMLMeterElement;
use crate::script::dom::html::htmlobjectelement::HTMLObjectElement;
use crate::script::dom::html::htmloptgroupelement::HTMLOptGroupElement;
use crate::script::dom::html::htmloptionelement::HTMLOptionElement;
use crate::script::dom::html::htmloutputelement::HTMLOutputElement;
use crate::script::dom::html::htmlpreelement::HTMLPreElement;
use crate::script::dom::html::htmlprogresselement::HTMLProgressElement;
use crate::script::dom::html::htmlscriptelement::HTMLScriptElement;
use crate::script::dom::html::htmlselectelement::HTMLSelectElement;
use crate::script::dom::html::htmlslotelement::HTMLSlotElement;
use crate::script::dom::html::htmlsourceelement::HTMLSourceElement;
use crate::script::dom::html::htmlstyleelement::HTMLStyleElement;
use crate::script::dom::html::htmltablecellelement::HTMLTableCellElement;
use crate::script::dom::html::htmltablecolelement::HTMLTableColElement;
use crate::script::dom::html::htmltableelement::HTMLTableElement;
use crate::script::dom::html::htmltablerowelement::HTMLTableRowElement;
use crate::script::dom::html::htmltablesectionelement::HTMLTableSectionElement;
use crate::script::dom::html::htmltemplateelement::HTMLTemplateElement;
use crate::script::dom::html::htmltextareaelement::HTMLTextAreaElement;
use crate::script::dom::html::htmltitleelement::HTMLTitleElement;
use crate::script::dom::html::htmltrackelement::HTMLTrackElement;
use crate::script::dom::html::htmlvideoelement::HTMLVideoElement;
use crate::script::dom::htmlbuttonelement::CommandState;
use crate::script::dom::htmldialogelement::HTMLDialogElement;
use crate::script::dom::mathmlelement::MathMLElement;
use crate::script::dom::node::{
    BindContext, ChildrenMutation, CloneChildrenFlag, MoveContext, Node, UnbindContext,
};
use crate::script::dom::shadowroot::shadowroot::ShadowRoot;
use crate::script::dom::svg::svgaelement::SVGAElement;
use crate::script::dom::svg::svgcircleelement::SVGCircleElement;
use crate::script::dom::svg::svgdefselement::SVGDefsElement;
use crate::script::dom::svg::svgelement::SVGElement;
use crate::script::dom::svg::svgellipseelement::SVGEllipseElement;
use crate::script::dom::svg::svggelement::SVGGElement;
use crate::script::dom::svg::svgimageelement::SVGImageElement;
use crate::script::dom::svg::svglineargradientelement::SVGLinearGradientElement;
use crate::script::dom::svg::svglineelement::SVGLineElement;
use crate::script::dom::svg::svgpathelement::SVGPathElement;
use crate::script::dom::svg::svgpatternelement::SVGPatternElement;
use crate::script::dom::svg::svgpolygonelement::SVGPolygonElement;
use crate::script::dom::svg::svgpolylineelement::SVGPolylineElement;
use crate::script::dom::svg::svgradialgradientelement::SVGRadialGradientElement;
use crate::script::dom::svg::svgrectelement::SVGRectElement;
use crate::script::dom::svg::svgstopelement::SVGStopElement;
use crate::script::dom::svg::svgsvgelement::SVGSVGElement;
use crate::script::dom::svg::svgsymbolelement::SVGSymbolElement;
use crate::script::dom::svg::svgtextelement::SVGTextElement;
use crate::script::dom::svg::svgtspanelement::SVGTSpanElement;
use crate::script::dom::svg::svguseelement::SVGUseElement;
use crate::script_bindings::root::DomRoot;

/// Trait to allow DOM nodes to opt-in to overriding (or adding to) common
/// behaviours. Replicates the effect of C++ virtual methods.
pub(crate) trait VirtualMethods {
    /// Returns self as the superclass of the implementation for this trait,
    /// if any.
    fn super_type(&self) -> Option<&dyn VirtualMethods>;

    /// Called when attributes of a node are mutated.
    /// <https://dom.spec.whatwg.org/#attribute-is-set>
    /// <https://dom.spec.whatwg.org/#attribute-is-removed>
    fn attribute_mutated(
        &self,
        cx: &mut js::context::JSContext,
        attr: AttrRef<'_>,
        mutation: AttributeMutation,
    ) {
        if let Some(s) = self.super_type() {
            s.attribute_mutated(cx, attr, mutation);
        }
    }

    /// Returns `true` if given attribute `attr` affects style of the
    /// given element.
    fn attribute_affects_presentational_hints(&self, attr: AttrRef<'_>) -> bool {
        match self.super_type() {
            Some(s) => s.attribute_affects_presentational_hints(attr),
            None => false,
        }
    }

    /// Returns the right AttrValue variant for the attribute with name `name`
    /// on this element.
    fn parse_plain_attribute(&self, name: &LocalName, value: DOMString) -> AttrValue {
        match self.super_type() {
            Some(s) => s.parse_plain_attribute(name, value),
            _ => AttrValue::String(value.into()),
        }
    }

    /// Invoked during a DOM tree mutation after a node becomes connected, once all
    /// related DOM tree mutations have been applied.
    /// <https://dom.spec.whatwg.org/#concept-node-post-connection-ext>
    fn post_connection_steps(&self, cx: &mut JSContext) {
        if let Some(s) = self.super_type() {
            s.post_connection_steps(cx);
        }
    }

    /// <https://dom.spec.whatwg.org/#concept-node-move-ext>
    fn moving_steps(&self, cx: &mut JSContext, context: &MoveContext) {
        if let Some(s) = self.super_type() {
            s.moving_steps(cx, context);
        }
    }

    /// Called when a Node is appended to a tree.
    fn bind_to_tree(&self, cx: &mut JSContext, context: &BindContext) {
        if let Some(s) = self.super_type() {
            s.bind_to_tree(cx, context);
        }
    }

    /// Called when a Node is removed from a tree.
    /// Implements removing steps:
    /// <https://dom.spec.whatwg.org/#concept-node-remove-ext>
    fn unbind_from_tree(&self, cx: &mut js::context::JSContext, context: &UnbindContext) {
        if let Some(s) = self.super_type() {
            s.unbind_from_tree(cx, context);
        }
    }

    /// Called on the parent when its children are changed.
    fn children_changed(&self, cx: &mut JSContext, mutation: &ChildrenMutation) {
        if let Some(s) = self.super_type() {
            s.children_changed(cx, mutation);
        }
    }

    /// Called during event dispatch after the bubbling phase completes.
    fn handle_event(&self, cx: &mut js::context::JSContext, event: &Event) {
        if let Some(s) = self.super_type() {
            s.handle_event(cx, event);
        }
    }

    /// <https://html.spec.whatwg.org/multipage/#is-valid-command-steps>
    fn is_valid_command_steps(&self, command: CommandState) -> bool {
        self.super_type()
            .is_some_and(|super_type| super_type.is_valid_command_steps(command))
    }

    /// <https://html.spec.whatwg.org/multipage/#command-steps>
    fn command_steps(
        &self,
        cx: &mut js::context::JSContext,
        button: DomRoot<HTMLButtonElement>,
        command: CommandState,
    ) -> bool {
        self.super_type()
            .is_some_and(|super_type| super_type.command_steps(cx, button, command))
    }

    /// <https://dom.spec.whatwg.org/#concept-node-adopt-ext>
    fn adopting_steps(&self, cx: &mut JSContext, old_doc: &Document) {
        if let Some(s) = self.super_type() {
            s.adopting_steps(cx, old_doc);
        }
    }

    /// <https://dom.spec.whatwg.org/#concept-node-clone-ext>
    fn cloning_steps(
        &self,
        cx: &mut JSContext,
        copy: &Node,
        maybe_doc: Option<&Document>,
        clone_children: CloneChildrenFlag,
    ) {
        if let Some(s) = self.super_type() {
            s.cloning_steps(cx, copy, maybe_doc, clone_children);
        }
    }

    /// Called on an element when it is popped off the stack of open elements
    /// of a parser.
    fn pop(&self, cx: &mut JSContext) {
        if let Some(s) = self.super_type() {
            s.pop(cx);
        }
    }
}

/// Obtain a VirtualMethods instance for a given Node-derived object. Any
/// method call on the trait object will invoke the corresponding method on the
/// concrete type, propagating up the parent hierarchy unless otherwise
/// interrupted.
pub(crate) fn vtable_for(node: &Node) -> &dyn VirtualMethods {
    match node.type_id() {
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLAnchorElement)) => {
            node.downcast::<HTMLAnchorElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLAreaElement)) => {
            node.downcast::<HTMLAreaElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLBaseElement)) => {
            node.downcast::<HTMLBaseElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLBodyElement)) => {
            node.downcast::<HTMLBodyElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLButtonElement)) => {
            node.downcast::<HTMLButtonElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLCanvasElement)) => {
            node.downcast::<HTMLCanvasElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLDetailsElement)) => {
            node.downcast::<HTMLDetailsElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLDialogElement)) => {
            node.downcast::<HTMLDialogElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLEmbedElement)) => {
            node.downcast::<HTMLEmbedElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLFieldSetElement)) => {
            node.downcast::<HTMLFieldSetElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLFontElement)) => {
            node.downcast::<HTMLFontElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLFormElement)) => {
            node.downcast::<HTMLFormElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLHeadElement)) => {
            node.downcast::<HTMLHeadElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLHRElement)) => {
            node.downcast::<HTMLHRElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLImageElement)) => {
            node.downcast::<HTMLImageElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLIFrameElement)) => {
            node.downcast::<HTMLIFrameElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLInputElement)) => {
            node.downcast::<HTMLInputElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLLabelElement)) => {
            node.downcast::<HTMLLabelElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLLIElement)) => {
            node.downcast::<HTMLLIElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLLinkElement)) => {
            node.downcast::<HTMLLinkElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLMarqueeElement)) => {
            node.downcast::<HTMLMarqueeElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLMediaElement(
            media_el,
        ))) => match media_el {
            HTMLMediaElementTypeId::HTMLVideoElement => {
                node.downcast::<HTMLVideoElement>().unwrap() as &dyn VirtualMethods
            },
            _ => node.downcast::<HTMLMediaElement>().unwrap() as &dyn VirtualMethods,
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLMetaElement)) => {
            node.downcast::<HTMLMetaElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLMeterElement)) => {
            node.downcast::<HTMLMeterElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLObjectElement)) => {
            node.downcast::<HTMLObjectElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLOptGroupElement)) => {
            node.downcast::<HTMLOptGroupElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLOptionElement)) => {
            node.downcast::<HTMLOptionElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLOutputElement)) => {
            node.downcast::<HTMLOutputElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLPreElement)) => {
            node.downcast::<HTMLPreElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLProgressElement)) => {
            node.downcast::<HTMLProgressElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLScriptElement)) => {
            node.downcast::<HTMLScriptElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLSelectElement)) => {
            node.downcast::<HTMLSelectElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLSourceElement)) => {
            node.downcast::<HTMLSourceElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLSlotElement)) => {
            node.downcast::<HTMLSlotElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLStyleElement)) => {
            node.downcast::<HTMLStyleElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTableElement)) => {
            node.downcast::<HTMLTableElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(
            HTMLElementTypeId::HTMLTableCellElement,
        )) => node.downcast::<HTMLTableCellElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTableColElement)) => {
            node.downcast::<HTMLTableColElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTableRowElement)) => {
            node.downcast::<HTMLTableRowElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(
            HTMLElementTypeId::HTMLTableSectionElement,
        )) => node.downcast::<HTMLTableSectionElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTemplateElement)) => {
            node.downcast::<HTMLTemplateElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTextAreaElement)) => {
            node.downcast::<HTMLTextAreaElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTitleElement)) => {
            node.downcast::<HTMLTitleElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::HTMLElement(HTMLElementTypeId::HTMLTrackElement)) => {
            node.downcast::<HTMLTrackElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::MathMLElement) => {
            node.downcast::<MathMLElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(
                SVGGeometryElementTypeId::SVGCircleElement,
            ),
        ))) => node.downcast::<SVGCircleElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(
                SVGGeometryElementTypeId::SVGEllipseElement,
            ),
        ))) => node.downcast::<SVGEllipseElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGImageElement,
        ))) => node.downcast::<SVGImageElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGTextContentElement(
                SVGTextContentElementTypeId::SVGTextPositioningElement(
                    SVGTextPositioningElementTypeId::SVGTextElement,
                ),
            ),
        ))) => node.downcast::<SVGTextElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGTextContentElement(
                SVGTextContentElementTypeId::SVGTextPositioningElement(
                    SVGTextPositioningElementTypeId::SVGTSpanElement,
                ),
            ),
        ))) => node.downcast::<SVGTSpanElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(SVGGeometryElementTypeId::SVGRectElement),
        ))) => node.downcast::<SVGRectElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(SVGGeometryElementTypeId::SVGLineElement),
        ))) => node.downcast::<SVGLineElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(
                SVGGeometryElementTypeId::SVGPolylineElement,
            ),
        ))) => node.downcast::<SVGPolylineElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(
                SVGGeometryElementTypeId::SVGPolygonElement,
            ),
        ))) => node.downcast::<SVGPolygonElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGeometryElement(SVGGeometryElementTypeId::SVGPathElement),
        ))) => node.downcast::<SVGPathElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGSVGElement,
        ))) => node.downcast::<SVGSVGElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGGElement,
        ))) => node.downcast::<SVGGElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGUseElement,
        ))) => node.downcast::<SVGUseElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGSymbolElement,
        ))) => node.downcast::<SVGSymbolElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGDefsElement,
        ))) => node.downcast::<SVGDefsElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGradientElement(
            SVGGradientElementTypeId::SVGLinearGradientElement,
        ))) => node.downcast::<SVGLinearGradientElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGradientElement(
            SVGGradientElementTypeId::SVGRadialGradientElement,
        ))) => node.downcast::<SVGRadialGradientElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGStopElement)) => {
            node.downcast::<SVGStopElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGPatternElement)) => {
            node.downcast::<SVGPatternElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGGraphicsElement(
            SVGGraphicsElementTypeId::SVGAElement,
        ))) => node.downcast::<SVGAElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::Element(ElementTypeId::SVGElement(SVGElementTypeId::SVGElement)) => {
            node.downcast::<SVGElement>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(ElementTypeId::Element) => {
            node.downcast::<Element>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::Element(_) => node.downcast::<HTMLElement>().unwrap() as &dyn VirtualMethods,
        NodeTypeId::DocumentFragment(DocumentFragmentTypeId::ShadowRoot) => {
            node.downcast::<ShadowRoot>().unwrap() as &dyn VirtualMethods
        },
        NodeTypeId::DocumentFragment(_) => {
            node.downcast::<DocumentFragment>().unwrap() as &dyn VirtualMethods
        },
        _ => node as &dyn VirtualMethods,
    }
}
