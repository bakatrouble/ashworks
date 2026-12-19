//! Vector/XML child checks (`check_vector`/`check_xml`): split from
//! `mxml_builder_checks.rs` for the layout line cap.

use flex_mxml::dom::{Attribute, Node};
use flex_mxml::r#gen::ValidationError;

use flex_mxml::r#gen::is_assignable_to;

use super::mxml_builder_checks::WalkCtx;
use super::states_checks::attr_value;

pub(super) fn check_vector(
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
) {
    if let Some(fixed) = attributes.iter().find(|a| a.name == "fixed")
        && flex_mxml::r#gen::is_binding_expression(&fixed.value)
    {
        out.push(ValidationError {
            line,
            message: "Data binding expression not allowed here.".to_string(),
        });
    }
    let Some(elem) = attr_value(attributes, "type") else {
        return;
    };
    let elem = elem.trim();
    for child in children {
        let bad = match child {
            // Character data is an `Object` rvalue (`processRValueNodes`
            // text arm): assignable only to `*`/`Object` targets.
            // Binding-expression text rides the binding checks.
            Node::Text(t) => {
                !t.trim().is_empty()
                    && !flex_mxml::r#gen::is_binding_expression(t.trim())
                    && !matches!(elem, "*" | "Object")
            }
            Node::Primitive { kind, .. } => !primitive_assignable(kind.as_str(), elem),
            Node::Application { tag, .. }
            | Node::Component { tag, .. }
            | Node::Anonymous { tag, .. } => match ctx.info(tag) {
                Some((class, info)) => {
                    // Java `TypeTable.isAssignableTo` (`TypeTable.java:
                    // 716-784`): identity/ancestors, NOTYPE always true.
                    let ok = is_assignable_to(&class, Some(&info), elem);
                    if ok {
                        false
                    } else {
                        out.push(wrong_element(elem, tag.line));
                        continue;
                    }
                }
                None => continue,
            },
            Node::Array { .. } => !matches!(elem, "*" | "Object" | "Array"),
            Node::Vector {
                attributes: inner, ..
            } => {
                let inner_type = attr_value(inner, "type").unwrap_or("").trim();
                !(elem == "*" || elem == "Object" || elem == format!("Vector.<{inner_type}>"))
            }
            Node::InlineComponent { children, .. } => {
                let inner = children.iter().find_map(|c| match c {
                    Node::Application { tag, .. }
                    | Node::Component { tag, .. }
                    | Node::Anonymous { tag, .. } => Some(tag),
                    _ => None,
                });
                match inner.and_then(|tag| ctx.info(tag)) {
                    Some((class, info)) => !is_assignable_to(&class, Some(&info), elem),
                    None => continue,
                }
            }
            _ => continue,
        };
        if bad {
            out.push(wrong_element(elem, line));
        }
    }
}

fn wrong_element(elem: &str, line: u32) -> ValidationError {
    ValidationError {
        line,
        message: format!("Elements of this Vector must be assignable to '{elem}'."),
    }
}

/// Primitive assignability (`Type.isAssignableTo` over the built-ins):
/// identity, numeric widening to `Number`, and the top types.
fn primitive_assignable(child: &str, elem: &str) -> bool {
    elem == "*"
        || elem == "Object"
        || child == elem
        || (elem == "Number" && (child == "int" || child == "uint"))
}

/// `XMLBuilder` + inherited-property initialization: inline XML with
/// more than one root errors, and an `id` naming an inherited property
/// of the root class with an incompatible type rejects the XML value
/// (`TypeIncompatibleInheritedPropertyInit`). External-source XML is
/// resolved by the analyzer instead and skips both checks.
pub(super) fn check_xml(
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
) {
    // With `source`, the inline children are ignored (the external
    // root replaces them) — no root-count check — but the id'd
    // declaration still registers against inherited properties.
    let has_source = attributes.iter().any(|a| a.name == "source");
    if !has_source && children.len() > 1 {
        out.push(ValidationError {
            line,
            message: "Only one root tag is allowed.".to_string(),
        });
    }
    if let Some(id) = attr_value(attributes, "id")
        && let Some(prop) = ctx
            .root_info
            .as_ref()
            .and_then(|info| info.properties.get(id))
        && let Some(property_type) = &prop.type_name
        && !matches!(property_type.as_str(), "XML" | "Object" | "*")
    {
        out.push(ValidationError {
                        line,
                        message: format!(
                            "Attempting to initialize inherited property '{id}' of type '{property_type}' with value of incompatible type 'XML'."
                        ),
                    });
    }
}
