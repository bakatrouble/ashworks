//! `SyntaxAnalyzer` node checks (split from `mxml_builder_checks`
//! for the layout cap): Binding attribute validity, Reparent
//! target/state requirements, Library/Private root position, and
//! inline-component/definition child counts
//! (`SyntaxAnalyzer.java:295-482`, messages in
//! `compiler_en.properties:169-196`).

use flex_mxml::dom::{Attribute, Document, Node};
use flex_mxml::r#gen::ValidationError;

use super::states_checks::{Gathered, attr_value};

/// `SyntaxAnalyzer.analyze(LibraryNode/PrivateNode)`
/// (`SyntaxAnalyzer.java:353-430`): a Library must be the first
/// non-mask child of the root, a Private the last (mask elements,
/// `StandardDefs.GRAPHICS_MASK = "mask"`, are exempt on either side).
pub(super) fn check_root_positions(doc: &Document, out: &mut Vec<ValidationError>) {
    let Node::Application { children, .. } = &doc.root else {
        return;
    };
    let is_mask = |node: &Node| match node {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => tag.local == "mask",
        _ => false,
    };
    for (index, child) in children.iter().enumerate() {
        match child {
            Node::Library { line, .. } if children[..index].iter().any(|s| !is_mask(s)) => {
                out.push(ValidationError {
                    line: *line,
                    message: "Library tag must be the first child of a document's root tag."
                        .to_string(),
                });
            }
            Node::Private { line, .. } if children[index + 1..].iter().any(|s| !is_mask(s)) => {
                out.push(ValidationError {
                    line: *line,
                    message: "Private tag must be the last child of a document's root tag."
                        .to_string(),
                });
            }
            _ => {}
        }
    }
}

/// One `SyntaxAnalyzer` node check; `true` when the node kind is
/// handled here (Binding/Reparent/inline-component/definition).
pub(super) fn check_syntax_node(
    node: &Node,
    out: &mut Vec<ValidationError>,
    gathered: &mut Gathered,
) -> bool {
    match node {
        Node::Binding { attributes, line } => {
            check_binding(attributes, *line, out);
            true
        }
        Node::InlineComponent { children, line, .. } => {
            // `analyze(InlineComponentNode)` (`SyntaxAnalyzer.java:472-482`).
            if children.is_empty() {
                out.push(ValidationError {
                    line: *line,
                    message: "Must define an inline component.".to_string(),
                });
            }
            true
        }
        Node::Definition {
            attributes,
            children,
            line,
        } => {
            // `analyze(DefinitionNode)` (`SyntaxAnalyzer.java:386-402`):
            // exactly one child (the grammar rejects a second at parse).
            if children.is_empty() {
                let name = attr_value(attributes, "name").unwrap_or_default();
                out.push(ValidationError {
                    line: *line,
                    message: format!("Definition '{name}' must have exactly one child element."),
                });
            }
            true
        }
        Node::Reparent {
            attributes, line, ..
        } => {
            check_reparent(attributes, *line, out, gathered);
            true
        }
        _ => false,
    }
}

/// `analyze(BindingNode)` (`SyntaxAnalyzer.java:295-324`): source/
/// destination presence, source != destination (exact string), and no
/// binding expression in the compile-time `twoWay` attribute.
fn check_binding(attributes: &[Attribute], line: u32, out: &mut Vec<ValidationError>) {
    let source = attr_value(attributes, "source");
    let destination = attr_value(attributes, "destination");
    if source.is_none_or(|v| v.trim().is_empty()) {
        out.push(ValidationError {
            line,
            message: "Binding must have a valid source.".to_string(),
        });
    }
    if destination.is_none_or(|v| v.trim().is_empty()) {
        out.push(ValidationError {
            line,
            message: "Binding must have a valid destination.".to_string(),
        });
    }
    if let (Some(source), Some(destination)) = (source, destination)
        && source == destination
    {
        out.push(ValidationError {
            line,
            message: "Binding source and destination can not be the same.".to_string(),
        });
    }
    if let Some(two_way) = attr_value(attributes, "twoWay")
        && flex_mxml::r#gen::is_binding_expression(two_way)
    {
        out.push(ValidationError {
            line,
            message:
                "Data binding expressions not supported with attributes processed at compile time."
                    .to_string(),
        });
    }
}

/// `analyze(ReparentNode)` (`SyntaxAnalyzer.java:326-348`): target
/// required (and not a binding expression), then
/// includeIn/excludeFrom required. Analyzer-failed reparents never
/// reach the builder state checks.
fn check_reparent(
    attributes: &[Attribute],
    line: u32,
    out: &mut Vec<ValidationError>,
    gathered: &mut Gathered,
) {
    let target = attr_value(attributes, "target");
    let target_ok = target.is_some_and(|t| !t.trim().is_empty());
    if !target_ok {
        out.push(ValidationError {
            line,
            message: "Reparent must have a target attribute defined.".to_string(),
        });
    } else if target.is_some_and(flex_mxml::r#gen::is_binding_expression) {
        out.push(ValidationError {
            line,
            message:
                "Data binding expressions not supported with attributes processed at compile time."
                    .to_string(),
        });
    }
    let include_attr = attr_value(attributes, "includeIn");
    let exclude_attr = attr_value(attributes, "excludeFrom");
    let states_ok = include_attr.is_some_and(|v| !v.trim().is_empty())
        || exclude_attr.is_some_and(|v| !v.trim().is_empty());
    if !states_ok {
        out.push(ValidationError {
            line,
            message: "Reparent must have either includeIn or excludeFrom defined.".to_string(),
        });
    }
    if target_ok && states_ok {
        super::states_checks::gather_filters(attributes, line, gathered);
        if let Some(target) = target {
            let include = super::states_checks::parse_string_list(include_attr);
            let exclude = super::states_checks::parse_string_list(exclude_attr);
            gathered
                .reparents
                .push((target.to_string(), (include, exclude, line)));
        }
    }
}
