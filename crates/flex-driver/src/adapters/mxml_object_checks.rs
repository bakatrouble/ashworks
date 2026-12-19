//! `fx:Object` literal child rules (`ComponentBuilder` dynamic routing
//! for the `Object` type): attribute-free same-namespace children are
//! dynamic properties (`ChildNodeHandler.java:115-152`,
//! `ComponentBuilder.java:665-708`, `DeclarationHandler.java:81-129`);
//! everything else resolves as a nested declaration, dependency-first
//! (`InterfaceCompiler.java:1861-1910`). Duplicates/mixed/text+attrs:
//! `AbstractBuilder.java:420-437,792-821`, `ComponentBuilder.java:649-662`.
//! Anonymous-graph contexts (`fx:Model`, service `request`) are not
//! checked here (`AnonymousObjectGraphBuilder.java:60-213`).

use std::collections::HashSet;

use flex_mxml::dom::{Attribute, Node, Tag};
use flex_mxml::r#gen::{ValidationError, resolve_tag_class};

use super::mxml_builder_checks::WalkCtx;
use super::mxml_model::children_of;

/// `<fx:Object>` literal predicate (`Grammar.jj` `parseObject`).
pub(super) fn is_object_literal(tag: &Tag) -> bool {
    matches!(
        tag.namespace.as_str(),
        "http://ns.adobe.com/mxml/2009" | "http://www.adobe.com/2006/mxml"
    ) && tag.local == "Object"
}

/// Special attributes (`ComponentBuilder.java:849-876`).
pub(super) const SPECIAL_ATTRS: &[&str] = &[
    "id",
    "includeIn",
    "excludeFrom",
    "itemCreationPolicy",
    "itemDestructionPolicy",
];

/// Declared state names anywhere in the document (pre-scan).
pub(super) fn declared_state_names(node: &Node, out: &mut Vec<String>) {
    if let Node::State { attributes, .. } = node
        && let Some(name) = attributes.iter().find(|a| a.name == "name")
    {
        out.push(name.value.clone());
    }
    for child in children_of(node) {
        declared_state_names(child, out);
    }
}

/// Resolution as in `DependencyAnalyzer.registerDependencies`
/// (`InterfaceCompiler.java:1861-1876`, `NameMappings.java:81-102`).
fn resolves(ctx: &WalkCtx, tag: &Tag) -> bool {
    if is_object_literal(tag) || (tag.local == "Array" && is_object_literal_ns(tag)) {
        return true;
    }
    ctx.info(tag).is_some()
        || (resolve_tag_class(tag, None).is_none() && resolve_tag_class(tag, ctx.check).is_some())
}

fn is_object_literal_ns(tag: &Tag) -> bool {
    matches!(
        tag.namespace.as_str(),
        "http://ns.adobe.com/mxml/2009" | "http://www.adobe.com/2006/mxml"
    )
}

/// Uppercase tags are already reported/cleared by the component-tag
/// pass (`adapters/mxml/component_tags.rs`): never double-report.
fn covered_by_tag_pass(tag: &Tag) -> bool {
    !tag.local.starts_with(|c: char| c.is_ascii_lowercase())
}

pub(super) fn err(out: &mut Vec<ValidationError>, line: u32, message: String) {
    out.push(ValidationError { line, message });
}

fn could_not_resolve(out: &mut Vec<ValidationError>, tag: &Tag) {
    err(
        out,
        tag.line,
        format!(
            "Could not resolve <{}> to a component implementation.",
            tag.qualified()
        ),
    );
}

/// `TextParser.isScopedName` (`TextParser.java:1133,1141`).
fn scoped_name(local: &str) -> Option<(&str, &str)> {
    let mut parts: Vec<&str> = local.split('.').collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    (parts.len() == 2 && !parts[0].is_empty() && !parts[1].is_empty()).then(|| (parts[0], parts[1]))
}

/// One rvalue node (`processRValueNodes`, `AbstractBuilder.java:917-1050`).
fn validate_value(node: &Node, ctx: &WalkCtx, out: &mut Vec<ValidationError>) -> usize {
    match node {
        Node::Array { children, .. } | Node::Vector { children, .. } => {
            children.iter().map(|c| validate_value(c, ctx, out)).sum()
        }
        Node::Component { tag, .. }
        | Node::Anonymous { tag, .. }
        | Node::Application { tag, .. } => {
            if resolves(ctx, tag) || covered_by_tag_pass(tag) {
                0
            } else {
                could_not_resolve(out, tag);
                1
            }
        }
        _ => 0,
    }
}

fn validate_grandchildren(
    children: &[Node],
    ctx: &WalkCtx,
    out: &mut Vec<ValidationError>,
) -> usize {
    children
        .iter()
        .filter(|c| !matches!(c, Node::Text(_)))
        .map(|c| validate_value(c, ctx, out))
        .sum()
}

fn element_parts(node: &Node) -> Option<(&Tag, &[Attribute], &[Node])> {
    match node {
        Node::Component {
            tag,
            attributes,
            children,
        }
        | Node::Anonymous {
            tag,
            attributes,
            children,
        }
        | Node::Application {
            tag,
            attributes,
            children,
        } => Some((tag, attributes, children)),
        _ => None,
    }
}

/// Walk entry: check `node` when it is an `fx:Object` literal.
pub(super) fn check_object_node(node: &Node, ctx: &WalkCtx, out: &mut Vec<ValidationError>) {
    if let Node::Component {
        tag,
        attributes,
        children,
    } = node
        && is_object_literal(tag)
    {
        check_object_literal(tag, attributes, children, ctx, out);
    }
}

/// Check one `fx:Object` literal element (dependency pass, then builder).
fn check_object_literal(
    parent_tag: &Tag,
    parent_attrs: &[Attribute],
    children: &[Node],
    ctx: &WalkCtx,
    out: &mut Vec<ValidationError>,
) {
    if dep_pass(parent_tag, children, ctx, out) == 0 {
        builder_pass(parent_tag, parent_attrs, children, ctx, out);
    }
}

/// Dependency pass first; any hit suppresses the builder pass.
fn dep_pass(
    parent_tag: &Tag,
    children: &[Node],
    ctx: &WalkCtx,
    out: &mut Vec<ValidationError>,
) -> usize {
    let mut dep_errors = 0;
    for child in children {
        match child {
            Node::Array { children: kids, .. } | Node::Vector { children: kids, .. } => {
                dep_errors += validate_grandchildren(kids, ctx, out);
            }
            Node::Xml {
                attributes,
                children: kids,
                ..
            }
            | Node::XmlList {
                attributes,
                children: kids,
                ..
            }
            | Node::Model {
                attributes,
                children: kids,
                ..
            } => {
                // `analyze(XMLNode/ModelNode)` scans no children
                // (`InterfaceCompiler.java:1708-1727`); only the
                // dynamic route scans them as grandchildren.
                if attributes.is_empty() {
                    dep_errors += validate_grandchildren(kids, ctx, out);
                }
            }
            Node::Component { .. } | Node::Anonymous { .. } | Node::Application { .. } => {
                let Some((tag, attrs, kids)) = element_parts(child) else {
                    continue;
                };
                if attrs.is_empty() && tag.namespace == parent_tag.namespace {
                    dep_errors += validate_grandchildren(kids, ctx, out);
                } else if !resolves(ctx, tag) && !covered_by_tag_pass(tag) {
                    could_not_resolve(out, tag);
                    dep_errors += 1;
                }
            }
            _ => {}
        }
    }
    dep_errors
}

/// Text child (`textContent`, `ComponentBuilder.java:649-662`): mixed
/// content at the CDATA line (approximated by the previous sibling's
/// opening line; the port DOM has no text line), else text+attributes.
fn builder_text(
    parent_attrs: &[Attribute],
    elements_present: bool,
    prev_elem_line: u32,
    parent_line: u32,
    out: &mut Vec<ValidationError>,
) {
    if elements_present {
        err(
            out,
            prev_elem_line,
            "Mixed content not allowed here.".into(),
        );
    } else if parent_attrs
        .iter()
        .any(|a| !SPECIAL_ATTRS.contains(&a.name.as_str()))
    {
        err(
            out,
            parent_line,
            "Component may not have both a text initializer and attributes.".into(),
        );
    }
}

/// Element child in the builder pass: dynamic route (scoped-state
/// validation + duplicate check) or nested declaration.
#[allow(
    clippy::too_many_arguments,
    reason = "threads the object-literal context (parent tag, walk ctx, declared states, seen set)"
)]
fn builder_element(
    tag: &Tag,
    attrs: &[Attribute],
    parent_tag: &Tag,
    ctx: &WalkCtx,
    declared_states: &[String],
    seen: &mut HashSet<String>,
    out: &mut Vec<ValidationError>,
) {
    if attrs.is_empty() && tag.namespace == parent_tag.namespace {
        match scoped_name(&tag.local) {
            Some((base, state)) => {
                if !declared_states.iter().any(|s| s == state) {
                    err(
                        out,
                        tag.line,
                        format!("State '{state}' was referenced without being declared."),
                    );
                }
                seen.insert(base.to_string());
            }
            None => super::mxml_object_kinds::dup_check(seen, &tag.local, tag.line, out),
        }
    } else if resolves(ctx, tag) {
        err(
            out,
            tag.line,
            "Component declarations are not allowed here.".into(),
        );
    }
}

/// Builder pass, in document order.
fn builder_pass(
    parent_tag: &Tag,
    parent_attrs: &[Attribute],
    children: &[Node],
    ctx: &WalkCtx,
    out: &mut Vec<ValidationError>,
) {
    let lang_prefix = &ctx.lang_prefix;
    let declared_states = &ctx.declared_states;
    let parent_line = parent_tag.line;
    let mut seen: HashSet<String> = parent_attrs
        .iter()
        .filter(|a| !SPECIAL_ATTRS.contains(&a.name.as_str()))
        .map(|a| a.name.split('.').next().unwrap_or(&a.name).to_string())
        .collect();
    let elements_present = children.iter().any(|c| !matches!(c, Node::Text(_)));
    let mut prev_elem_line = parent_line;
    for child in children {
        match child {
            Node::Text(t) if t.trim().is_empty() => {}
            Node::Text(_) => builder_text(
                parent_attrs,
                elements_present,
                prev_elem_line,
                parent_line,
                out,
            ),
            Node::Primitive {
                kind,
                attributes,
                line,
                ..
            } => {
                prev_elem_line = *line;
                let allowed_only = !attributes.is_empty()
                    && attributes
                        .iter()
                        .all(|a| a.name == "source" || SPECIAL_ATTRS.contains(&a.name.as_str()));
                if allowed_only {
                    err(
                        out,
                        *line,
                        "Component declarations are not allowed here.".into(),
                    );
                } else if attributes.is_empty() {
                    let ty = flex_mxml::dom::PrimitiveKind::as_str(*kind);
                    super::mxml_object_kinds::dup_check(&mut seen, ty, *line, out);
                }
            }
            Node::Array { attributes, .. } => {
                let line = super::mxml_object_kinds::first_child_line(child).max(1);
                prev_elem_line = line;
                super::mxml_object_kinds::array_child(
                    attributes,
                    line,
                    lang_prefix,
                    &mut seen,
                    out,
                );
            }
            Node::Xml { .. } | Node::XmlList { .. } | Node::Model { .. } | Node::Vector { .. } => {
                if let Some((kind, attrs, line)) =
                    super::mxml_object_kinds::value_kind(child, parent_line)
                {
                    prev_elem_line = line;
                    super::mxml_object_kinds::value_child(kind, attrs, line, &mut seen, out);
                }
            }
            Node::Script { .. }
            | Node::Declarations { .. }
            | Node::Library { .. }
            | Node::Reparent { .. } => {
                prev_elem_line = super::mxml_object_kinds::node_line(child).max(prev_elem_line);
            }
            Node::Component { .. } | Node::Anonymous { .. } | Node::Application { .. } => {
                let Some((tag, attrs, _)) = element_parts(child) else {
                    continue;
                };
                prev_elem_line = tag.line;
                builder_element(tag, attrs, parent_tag, ctx, declared_states, &mut seen, out);
            }
            other => {
                prev_elem_line = super::mxml_object_kinds::node_line(other).max(prev_elem_line);
                super::mxml_object_kinds::illegal_language_node(
                    other,
                    lang_prefix,
                    parent_line,
                    out,
                );
            }
        }
    }
}
