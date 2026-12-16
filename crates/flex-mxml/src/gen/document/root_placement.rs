//! Root-placement check for default-property-less roots
//! (`DocumentChildNodeHandler.nestedDeclaration`,
//! `DocumentBuilder.java:666-711`), shared by the generator's
//! root walk and the compiler-core parse1 builder checks (the
//! Java builder runs before the ASC passes that type-check
//! binding chains, so the placement diagnostic must surface
//! ahead of downstream typing errors).

use crate::dom::Node;

use super::super::manifest::{is_object_literal, resolve_tag_class};
use super::super::model::{ComponentInfo, ValidationError};
use super::super::names::is_assignable_to;
use super::super::{Codegen, PackageClassCheck};

/// Placement errors for direct root children when the root class
/// declares no `[DefaultProperty]` (`ChildNodeHandler.unknown`
/// routing, `ChildNodeHandler.java:171-184`): a value-node child
/// is visual content only when the parent is a container
/// (`StandardDefs.isContainer`: `mx.core.IContainer`-assignable,
/// `StandardDefs.java:762-766`) and the child implements
/// `mx.core.IUIComponent` (`:789-792`); `RadioButtonGroup`
/// children of containers are exempt (`:686-693`). Anything else
/// logs `NestedDeclaration` ("since it does not implement
/// 'mx.core.IUIComponent'", `compiler_en.properties:204`) per
/// child. Spark graphic primitives keep their own
/// `SparkPrimitiveInHalo` diagnostic from the model-collection
/// layer (`DocumentBuilder.java:700-707` branch), so
/// `spark.core.IGraphicElement` children stay exempt here.
/// MXML 2006 documents route elsewhere (`super.
/// nestedDeclaration()`, `:668-671`) and stay silent. `fx:Array`
/// children carry no source line in the port DOM and are not
/// reached by this check. A missing `[DefaultProperty]` only
/// proves the Java null when the model harvested the root's
/// full ancestor chain (reaching the `Object` root); partial
/// views stay lenient, like the other model-backed checks.
/// Whether a direct halo-root child is a declaration rather than
/// root content (`DocumentBuilder.defaultPropertyElement` /
/// `nestedDeclaration`, `DocumentBuilder.java:646-664,666-683,720-723`):
/// MXML 2006 documents route value-node children to
/// `NestedDeclarationNodeHandler` (declarations) except visual
/// (`mx.core.IUIComponent`) children of containers (and the
/// `RadioButtonGroup` exemption, `:686-693`). Value-node kinds
/// (`Array`/`XML`/`XMLList`/primitives/`Vector`/`Model`/RPC
/// services) are never visual; component children route only when
/// the model harvested the full ancestor chain (partial views stay
/// content, mirroring `no_default_root_errors`).
pub fn halo_root_is_declaration(
    node: &Node,
    check: Option<&PackageClassCheck>,
    info_for: &dyn Fn(&str) -> Option<ComponentInfo>,
) -> bool {
    match node {
        Node::Array { .. }
        | Node::Xml { .. }
        | Node::XmlList { .. }
        | Node::Primitive { .. }
        | Node::Vector { .. }
        | Node::Model { .. }
        | Node::HttpService { .. }
        | Node::RemoteObject { .. }
        | Node::WebService { .. } => true,
        Node::Component { tag, .. } => {
            if Codegen::is_named_property(node) {
                return false;
            }
            if is_object_literal(tag) {
                return true;
            }
            let Some(class) = resolve_tag_class(tag, check) else {
                return false;
            };
            if class == "Array" || class == "Object" {
                return true;
            }
            let Some(info) = info_for(&class) else {
                return false;
            };
            if !info.ancestors.contains("Object") && class != "Object" {
                return false;
            }
            !(is_assignable_to(&class, Some(&info), "mx.core.IUIComponent")
                || is_assignable_to(&class, Some(&info), "mx.core.IVisualElement")
                || is_assignable_to(&class, Some(&info), "mx.controls.RadioButtonGroup")
                || is_assignable_to(&class, Some(&info), "spark.components.RadioButtonGroup"))
        }
        _ => false,
    }
}

pub fn no_default_root_errors(
    children: &[Node],
    root_class: &str,
    root_info: &ComponentInfo,
    is_2006: bool,
    check: Option<&PackageClassCheck>,
    info_for: &dyn Fn(&str) -> Option<ComponentInfo>,
) -> Vec<ValidationError> {
    if is_2006 || !root_info.ancestors.contains("Object") {
        return Vec::new();
    }
    // `StandardDefs.isContainer` (`StandardDefs.java:762-766`):
    // `IContainer`-assignable or a `Repeater` — a repeater root's
    // visual children are content, not nested declarations.
    let is_container = is_assignable_to(root_class, Some(root_info), "mx.core.IContainer")
        || super::super::repeater::is_repeater_class(root_class, Some(root_info));
    let flat: Vec<&Node> = super::super::flatten(children)
        .into_iter()
        .map(|fc| fc.node)
        .collect();
    let mut errors: Vec<ValidationError> = Vec::new();
    for child in &flat {
        let (local, line, class) = match child {
            Node::Component { tag, .. } => {
                if Codegen::is_named_property(child) {
                    continue;
                }
                let Some(class) = resolve_tag_class(tag, check) else {
                    continue;
                };
                (tag.local.clone(), tag.line, Some(class))
            }
            Node::Anonymous { tag, .. } => (tag.local.clone(), tag.line, None),
            Node::Primitive { kind, line, .. } => (kind.as_str().to_string(), *line, None),
            _ => continue,
        };
        if let Some(class) = &class {
            let info = info_for(class);
            // Only fire when the model harvested the child's
            // full ancestor chain (reaching the `Object` root;
            // `Object` itself is its own root): without it the
            // assignability exemptions below cannot be answered
            // reliably (partial views stay lenient, mirroring the
            // default-property path).
            if info
                .as_ref()
                .is_none_or(|i| !i.ancestors.contains("Object") && class != "Object")
            {
                continue;
            }
            if info
                .as_ref()
                .is_some_and(|i| i.ancestors.contains("spark.core.IGraphicElement"))
            {
                continue;
            }
            let assignable = |target: &str| is_assignable_to(class, info.as_ref(), target);
            if is_container
                && (assignable("mx.core.IUIComponent")
                    || assignable("mx.core.IVisualElement")
                    || assignable("mx.controls.RadioButtonGroup")
                    || assignable("spark.components.RadioButtonGroup"))
            {
                continue;
            }
        }
        errors.push(ValidationError {
            line,
            message: format!(
                "'{local}' declaration must be contained within the <Declarations> tag since it does not implement 'mx.core.IUIComponent'."
            ),
        });
    }
    errors
}
