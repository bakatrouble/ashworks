//! Factory-body id/design-layer wiring (`ValueInitializer` tail:
//! id, designLayer/addLayer, document, initialized, member assign,
//! bindings — ValueInitializer.java:511-542,601-628,855-943).
//!
//! Split from `factory/mod` for the 400-line cap.

use genco::quote;

use super::super::model::ComponentInfo;
use super::super::names::uses_initialized;
use super::super::{Codegen, GenError, LayerInfo};
use crate::dom::Node;

impl Codegen<'_> {
    /// Tail wiring of one factory body, after default content: the
    /// layer parent resolves here (`analyze(LayeredNode)` runs
    /// `processLayerParent` after children,
    /// ComponentBuilder.java:103-107,209-252), then the id /
    /// designLayer / document / initialized lines in
    /// `ValueInitializer` order, then member assignment and
    /// binding execution.
    pub(crate) fn emit_id_wiring(
        &mut self,
        lines: &mut Vec<genco_as3::Tokens>,
        class: &str,
        info: Option<&ComponentInfo>,
        member: Option<&str>,
        chain: &[LayerInfo],
        pre_member: &[String],
    ) -> Result<(), GenError> {
        let layer_parent_id = self.ensure_layers(chain)?;
        let is_layer_self = class == "mx.core.DesignLayer";
        let design_line = if !is_layer_self
            && layer_parent_id.is_some()
            && Self::is_visual_element(class, info)
        {
            layer_parent_id.as_deref().map(|parent| {
                let parent = parent.to_string();
                quote!(temp.designLayer = $parent;)
            })
        } else {
            None
        };
        if let Some(id) = member {
            if is_layer_self && let Some(parent) = &layer_parent_id {
                // Nested layers register with their parent layer
                // (`ValueInitializer.java:522-525,872-894`).
                lines.push(quote!($parent.addLayer(temp);));
            }
            // `mx.core.DesignLayer` implements `IMXMLObject`
            // (DesignLayer.as:49), so it publishes through
            // `initialized` even without harvested metadata.
            if uses_initialized(info) || is_layer_self {
                if let Some(line) = &design_line {
                    lines.push(line.clone());
                }
                // No trailing semicolon, like the reference.
                lines.push(
                    quote!(temp.initialized(this, $(super::super::genco_render::quoted(id)))),
                );
            } else {
                // Java tests id and document independently
                // (`ValueInitializer.java:511-542`): the id line needs
                // `IDeferredInstantiationUIComponent`, the document
                // line needs `IUIComponent`; the designLayer line
                // sits between them (`ValueInitializer.java:519-530`).
                if Self::publishes_id(class, info) {
                    lines.push(quote!(temp.id = $(super::super::genco_render::quoted(id));));
                }
                if let Some(line) = &design_line {
                    lines.push(line.clone());
                }
                if Self::uses_document(class, info) {
                    lines.push(super::super::genco_render::raw(
                        "if (!temp.document) temp.document = this;",
                    ));
                }
            }
            // Halo-container `_documentDescriptor` assignment
            // (`ValueInitializer.java:533-561`): after the id /
            // document lines, before member assignment.
            lines.extend(
                pre_member
                    .iter()
                    .map(|line| super::super::genco_render::raw(line)),
            );
            lines.push(quote!($id = temp;));
            lines.push(quote!(mx.binding.BindingManager.executeBindings(this, $(super::super::genco_render::quoted(id)), $id);));
        } else {
            if let Some(line) = &design_line {
                lines.push(line.clone());
            }
            if class.starts_with("fxg.views.") {
                // FXG graphic elements publish via `initialized` even
                // without an id (no trailing semicolon, like the reference).
                lines.push(super::super::genco_render::raw(
                    "temp.initialized(this, null)",
                ));
            } else if Self::uses_document(class, info) {
                lines.push(super::super::genco_render::raw(
                    "if (!temp.document) temp.document = this;",
                ));
            }
            // Anonymous halo-container values take the descriptor
            // assignment at the same position.
            lines.extend(
                pre_member
                    .iter()
                    .map(|line| super::super::genco_render::raw(line)),
            );
        }
        Ok(())
    }

    /// Whether `temp` gets the `temp.id = …` line: Java
    /// `ValueInitializer.generateBody` (`ValueInitializer.java:511-515`)
    /// emits it iff `standardDefs.isIUIComponentWithIdProperty(selfType)`
    /// — assignability to `mx.core.IDeferredInstantiationUIComponent`
    /// (`StandardDefs.java:908-918`). The `mx.states.*` overrides
    /// (`OverrideBase`, never `UIComponent`), layouts, services, and
    /// collections all fail that test by ancestry. Without a type
    /// table the pre-existing unknown-class shape (publish) is kept.
    pub(crate) fn publishes_id(class: &str, info: Option<&ComponentInfo>) -> bool {
        match info {
            Some(info) => super::super::names::is_assignable_to(
                class,
                Some(info),
                "mx.core.IDeferredInstantiationUIComponent",
            ),
            None => true,
        }
    }

    /// Whether `temp` gets the `if (!temp.document)` line: Java emits
    /// it inside the `isIUIComponent(selfType)` block
    /// (`ValueInitializer.java:528-542`). The `initialized()` family
    /// (`IMXMLObject` assignability/metadata) publishes through
    /// `initialized(...)` instead and never takes the document line,
    /// matching the port's existing split. Without a type table the
    /// pre-existing unknown-class shape (document line) is kept.
    pub(crate) fn uses_document(class: &str, info: Option<&ComponentInfo>) -> bool {
        match info {
            Some(info) => {
                super::super::names::is_assignable_to(class, Some(info), "mx.core.IUIComponent")
                    && !uses_initialized(Some(info))
            }
            None => true,
        }
    }

    /// Whether a layered value takes the `designLayer` assignment:
    /// Java gates it on `IVisualElement` assignability
    /// (`ValueInitializer.java:526,897`; `StandardDefs.
    /// INTERFACE_IVISUALELEMENT`, StandardDefs.java:216). Without a
    /// type table the pre-existing unknown-class shape is kept.
    pub(crate) fn is_visual_element(class: &str, info: Option<&ComponentInfo>) -> bool {
        match info {
            Some(info) => {
                super::super::names::is_assignable_to(class, Some(info), "mx.core.IVisualElement")
            }
            None => true,
        }
    }

    /// True for property elements (`<s:layout>`, `<s:helpContent>`, …):
    /// lowercase locals in a component namespace.
    pub(crate) fn is_named_property(node: &Node) -> bool {
        match node {
            Node::Component { tag, .. } => super::super::manifest::is_named_property_tag(tag),
            _ => false,
        }
    }
}
