//! Builder-phase attribute/context rules (`AbstractBuilder` /
//! `TextParser` parity): `@` directives, two-way effect bindings,
//! state-filter bindings, `Vector` fixed bindings, plus the
//! empty-handler and deprecated-type warnings. Runs in `parse1`
//! before embedding/binding validation (the builder rejects these).

use std::collections::HashMap;

use flex_mxml::dom::{Attribute, Document, Node, Tag};
use flex_mxml::r#gen::{ComponentInfo, PackageClassCheck, ValidationError, is_assignable_to};

use super::mxml_model::{children_of, class_info};
use super::states_checks::{Gathered, attr_value};
use crate::resolve::{AbcCache, AbcMemberTables};

/// All builder errors in walk order, plus warnings (`(line, message)`).
pub fn builder_errors(
    doc: &Document,
    tables: &AbcMemberTables,
    cache: &AbcCache,
    check: Option<&PackageClassCheck>,
    views: &HashMap<String, ComponentInfo>,
) -> (Vec<ValidationError>, Vec<(u32, String)>) {
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    let mut gathered = super::states_checks::Gathered::default();
    let root_info = super::mxml_model::root_tag(doc)
        .and_then(|tag| class_info(tag, tables, cache, check, views))
        .map(|(_, info)| info);
    walk(
        &doc.root,
        &WalkCtx {
            tables,
            cache,
            check,
            views,
            root_info,
        },
        &mut out,
        &mut warnings,
        &mut gathered,
    );
    super::states_checks::check_state_filters(&gathered, &mut out);
    super::states_checks::check_reparents(&gathered, &mut out);
    (out, warnings)
}

struct WalkCtx<'a> {
    tables: &'a AbcMemberTables<'a>,
    cache: &'a AbcCache,
    check: Option<&'a PackageClassCheck>,
    views: &'a HashMap<String, ComponentInfo>,
    /// Merged view of the document root class (inherited-property
    /// initialization checks).
    root_info: Option<ComponentInfo>,
}

impl WalkCtx<'_> {
    fn info(&self, tag: &Tag) -> Option<(String, ComponentInfo)> {
        class_info(tag, self.tables, self.cache, self.check, self.views)
    }
}

fn walk(
    node: &Node,
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
    warnings: &mut Vec<(u32, String)>,
    gathered: &mut Gathered,
) {
    match node {
        Node::Application {
            tag, attributes, ..
        }
        | Node::Component {
            tag, attributes, ..
        }
        | Node::Anonymous {
            tag, attributes, ..
        } => {
            check_attributes(tag, attributes, ctx, out, warnings);
            // Class-level `[Deprecated]` on the element type.
            if let Some((class, info)) = ctx.info(tag)
                && let Some(deprecated) = &info.deprecated
            {
                let name = class.rsplit('.').next().unwrap_or(&class);
                warnings.push((tag.line, deprecated.warning_text(name)));
            }
            super::states_checks::gather_element(tag, attributes, gathered);
        }
        Node::State { attributes, .. } => {
            if let Some(name) = attr_value(attributes, "name") {
                gathered.declared.push(name.to_string());
                // `processStateNode`: `stateGroups=` membership (only
                // source of groups; `basedOn` never groups).
                for group in
                    super::states_checks::parse_string_list(attr_value(attributes, "stateGroups"))
                {
                    gathered
                        .groups
                        .entry(group)
                        .or_default()
                        .push(name.to_string());
                }
            }
        }
        Node::Reparent {
            attributes, line, ..
        } => {
            super::states_checks::gather_filters(attributes, *line, gathered);
            if let Some(target) = super::states_checks::attr_value(attributes, "target") {
                let include = super::states_checks::parse_string_list(
                    super::states_checks::attr_value(attributes, "includeIn"),
                );
                let exclude = super::states_checks::parse_string_list(
                    super::states_checks::attr_value(attributes, "excludeFrom"),
                );
                gathered
                    .reparents
                    .push((target.to_string(), (include, exclude, *line)));
            }
        }
        Node::Vector {
            attributes,
            children,
            line,
        } => {
            if let Some(fixed) = attributes.iter().find(|a| a.name == "fixed")
                && is_binding_expression(&fixed.value)
            {
                out.push(ValidationError {
                    line: *line,
                    message: "Data binding expression not allowed here.".to_string(),
                });
            }
            check_vector(attributes, children, *line, ctx, out);
        }
        Node::Xml {
            attributes,
            children,
            line,
        } => {
            check_xml(attributes, children, *line, ctx, out);
        }
        _ => {}
    }
    for child in children_of(node) {
        walk(child, ctx, out, warnings, gathered);
    }
}

/// `AbstractBuilder` attribute-value rules for one element.
fn check_attributes(
    tag: &Tag,
    attributes: &[Attribute],
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
    warnings: &mut Vec<(u32, String)>,
) {
    let info = ctx.info(tag).map(|(_, info)| info);
    for attr in attributes {
        let base = attr.name.split('.').next().unwrap_or(&attr.name);
        // `processStateAttributes`: no bindings on state filters.
        if attr.name == "includeIn" || attr.name == "excludeFrom" {
            if is_binding_expression(&attr.value) {
                out.push(ValidationError {
                    line: tag.line,
                    message: format!(
                        "Initializer for '{}': data binding expression not allowed here.",
                        attr.name
                    ),
                });
            }
            continue;
        }
        // `processEventText`: empty handler body warns (raw-length check).
        if attr.value.is_empty() && info.as_ref().is_some_and(|info| info.events.contains(base)) {
            warnings.push((tag.line, "Event handler is empty.".to_string()));
            continue;
        }
        // Compile-time `@` directives (`TextParser.parseAtFunction`).
        if let Some(function) = at_function_name(&attr.value) {
            check_directive(tag, attr, base, function, info.as_ref(), out);
            continue;
        }
        // `processEffectText`: two-way bindings are not allowed on effects.
        if is_two_way_binding(&attr.value)
            && info
                .as_ref()
                .is_some_and(|info| info.effects.contains(base))
        {
            out.push(ValidationError {
                line: tag.line,
                message: format!(
                    "Initializer for '{base}': two-way data binding expression not allowed here."
                ),
            });
        }
    }
}

fn check_directive(
    tag: &Tag,
    attr: &Attribute,
    base: &str,
    function: &str,
    info: Option<&ComponentInfo>,
    out: &mut Vec<ValidationError>,
) {
    let line = tag.line;
    match function {
        // Handled by the lowering's own checks (group A).
        "Embed" | "ContextRoot" => {}
        "Resource" => {
            if at_function_params(&attr.value).trim().is_empty() {
                out.push(ValidationError {
                    line,
                    message: "No parameters provided for @Resource().".to_string(),
                });
            }
        }
        "Clear" => {
            // Effects do not reject `@Clear` in the reference.
            if info.is_some_and(|info| info.effects.contains(base)) {
                return;
            }
            if !attr.name.contains('.') {
                let message = if info.is_some_and(|info| info.styles.contains_key(base)) {
                    "@Clear directive may only be used for state-specific style properties."
                } else {
                    "@Clear may only be used with state-specific properties."
                };
                out.push(ValidationError {
                    line,
                    message: message.to_string(),
                });
            }
        }
        _ => {
            out.push(ValidationError {
                line,
                message: format!("Initializer for '{base}': unrecognized compile-time directive."),
            });
        }
    }
}

/// `TextParser.getAtFunctionName`: `@Name(...)` with a closing paren.
fn at_function_name(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if !trimmed.starts_with('@') {
        return None;
    }
    let open = trimmed.find('(')?;
    if open <= 1 || !trimmed[open..].contains(')') {
        return None;
    }
    Some(&trimmed[1..open])
}

/// Text between the directive's parentheses (`@Resource(bundle=…)`).
fn at_function_params(value: &str) -> &str {
    let trimmed = value.trim();
    let Some(open) = trimmed.find('(') else {
        return "";
    };
    let rest = &trimmed[open + 1..];
    rest.split(')').next().unwrap_or(rest)
}

/// `TextParser.isBindingExpression` (`TextParser.java:931-946`, the
/// port in `flex-mxml::gen`): the first unescaped `{` with its
/// matching unescaped `}` (`StringUtils.findClosingToken` nesting).
fn is_binding_expression(value: &str) -> bool {
    flex_mxml::r#gen::is_binding_expression(value)
}

/// `TextParser.isTwoWayBindingExpression` (`TextParser.java:955-976`):
/// the first unescaped `{` immediately after the first unescaped
/// `@`, with its matching `}`.
fn is_two_way_binding(value: &str) -> bool {
    flex_mxml::r#gen::is_two_way_binding_expression(value)
}

/// `VectorBuilder.ElementNodeHandler`: every element child must be
/// assignable to the declared element type; one error per bad child
/// at the child (component children carry their tag line; primitive
/// children share the Vector's line, as in the reference output for
/// single-line vectors).
fn check_vector(
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
) {
    let Some(elem) = attr_value(attributes, "type") else {
        return;
    };
    let elem = elem.trim();
    for child in children {
        let bad = match child {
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
fn check_xml(
    attributes: &[Attribute],
    children: &[Node],
    line: u32,
    ctx: &WalkCtx<'_>,
    out: &mut Vec<ValidationError>,
) {
    if attributes.iter().any(|a| a.name == "source") {
        return;
    }
    if children.len() > 1 {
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
