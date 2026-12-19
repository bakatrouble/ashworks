//! `SyntaxAnalyzer` node checks (split from `mxml_builder_checks`
//! for the layout cap): Binding attribute validity, Reparent
//! target/state requirements, Library/Private root position, and
//! inline-component/definition child counts
//! (`SyntaxAnalyzer.java:295-482`, messages in
//! `compiler_en.properties:169-196`).

use std::collections::HashMap;

use flex_mxml::dom::{Attribute, Document, Node};
use flex_mxml::r#gen::{ComponentInfo, PackageClassCheck, ValidationError};

use super::states_checks::{Gathered, attr_value};
use flex_resolve::resolve::{AbcCache, AbcMemberTables};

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
            Node::Private {
                attributes, line, ..
            } => {
                check_private_attrs(attributes, *line, doc, out);
                if children[index + 1..].iter().any(|s| !is_mask(s)) {
                    out.push(ValidationError {
                        line: *line,
                        message: "Private tag must be the last child of a document's root tag."
                            .to_string(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// `analyze(PrivateNode)` extra-attribute pass
/// (`SyntaxAnalyzer.java:403-405` calling `checkForExtraAttributes`
/// at `:532-587` with `PrivateNode.attributes = {}`
/// (`PrivateNode.java:38-41`): every attribute is unknown except
/// foreign-namespace ones, which document-version-4+ documents
/// ignore as design-time metadata. The language-namespace arm is
/// resolved through the root `xmlns` map (`Document.prefix_ns`);
/// unqualified and language-namespace attributes report (scoped
/// names report their base), `includeIn`/`excludeFrom` report the
/// language-tag message.
fn check_private_attrs(
    attributes: &[Attribute],
    line: u32,
    doc: &Document,
    out: &mut Vec<ValidationError>,
) {
    for attr in attributes {
        let (prefix, local) = match attr.name.split_once(':') {
            Some((p, l)) => (Some(p), l),
            None => (None, attr.name.as_str()),
        };
        let base = local.split('.').next().unwrap_or(local);
        if local == base && (base == "includeIn" || base == "excludeFrom") {
            out.push(ValidationError {
                line,
                message: "The includeIn and excludeFrom attributes are not allowed on MXML language tag 'Private'.".to_string(),
            });
            continue;
        }
        let message = match prefix {
            None => Some(format!("Unknown attribute: {base} on <fx:Private>")),
            Some(p) => {
                let uri = doc
                    .prefix_ns
                    .iter()
                    .find(|(decl, _)| decl == p)
                    .map(|(_, uri)| uri.as_str());
                match uri {
                    Some(u) if doc.language_namespace.as_deref() == Some(u) => {
                        Some(format!("Unknown attribute: {u}:{base} on <fx:Private>"))
                    }
                    _ => None,
                }
            }
        };
        if let Some(message) = message {
            out.push(ValidationError { line, message });
        }
    }
}

/// One `SyntaxAnalyzer` node check; `true` when the node kind is
/// handled here (Binding/Reparent/inline-component/definition).
pub(super) fn check_syntax_node(
    node: &Node,
    lang_prefix: &str,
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
        Node::Primitive {
            kind,
            attributes,
            line,
            ..
        } => {
            // `SyntaxAnalyzer.checkForExtraAttributes` against
            // `PrimitiveNode.attributes` (`PrimitiveNode.java:37-47`):
            // only `id`/`source`/state-companion attributes are
            // allowed; anything else is `Unknown attribute: <name>
            // on <fx|mx:Kind>`.
            const ALLOWED: &[&str] = &[
                "id",
                "source",
                "includeIn",
                "excludeFrom",
                "itemCreationPolicy",
                "itemDestructionPolicy",
            ];
            for attr in attributes {
                if !ALLOWED.contains(&attr.name.as_str()) {
                    out.push(ValidationError {
                        line: *line,
                        message: format!(
                            "Unknown attribute: {} on <{}:{}>",
                            attr.name,
                            lang_prefix,
                            kind.as_str()
                        ),
                    });
                }
            }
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

/// Root-placement diagnostics (`DocumentChildNodeHandler.
/// nestedDeclaration`, `DocumentBuilder.java:666-711`): misplaced
/// declarations under a default-property-less root, plus the twin
/// dispatch under a default-property root. Returns the placed-failed
/// direct root children so the walk can skip their per-child checks.
#[allow(
    clippy::too_many_arguments,
    reason = "threads the builder tables/views beside the document"
)]
pub(super) fn root_placement_errors(
    doc: &Document,
    root_class_info: Option<&(String, ComponentInfo)>,
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    check: Option<&PackageClassCheck>,
    views: &HashMap<String, ComponentInfo>,
    out: &mut Vec<ValidationError>,
) -> std::collections::HashSet<*const Node> {
    // Misplaced declarations under a default-property-less root
    // (`DocumentChildNodeHandler.nestedDeclaration`,
    // `DocumentBuilder.java:666-711`): the builder logs these in
    // parse1, ahead of the ASC passes that type-check binding
    // chains, so the placement diagnostic wins over downstream
    // typing errors. Shared rule with the generator's root walk
    // (`flex_mxml::gen::no_default_root_errors`).
    if let Some((root_class, info)) = root_class_info
        && info.default_property.is_none()
    {
        out.extend(flex_mxml::r#gen::no_default_root_errors(
            super::mxml_model::children_of(&doc.root),
            root_class,
            info,
            doc.language_namespace.as_deref() == Some("http://www.adobe.com/2006/mxml"),
            check,
            &|q| {
                views
                    .get(q)
                    .cloned()
                    .or_else(|| flex_resolve::resolve::component_info(tables, cache, q))
            },
        ));
    }
    // Root placement under a default-property root (the twin
    // `nestedDeclaration` dispatch,
    // `flex_mxml::gen::root_default_errors`): placement diagnostics
    // pre-empt the per-child declaration checks for the same node
    // (the walk skips those children via `root_placed_failures`).
    let mut root_placed_failures: std::collections::HashSet<*const Node> =
        std::collections::HashSet::new();
    if let Some((_, info)) = root_class_info
        && info.default_property.is_some()
    {
        let (errors, failed) = flex_mxml::r#gen::root_default_errors(
            super::mxml_model::children_of(&doc.root),
            info,
            doc.language_namespace.as_deref() == Some("http://www.adobe.com/2006/mxml"),
            check,
            &|q| {
                views
                    .get(q)
                    .cloned()
                    .or_else(|| flex_resolve::resolve::component_info(tables, cache, q))
            },
        );
        out.extend(errors);
        root_placed_failures.extend(failed);
    }
    root_placed_failures
}
