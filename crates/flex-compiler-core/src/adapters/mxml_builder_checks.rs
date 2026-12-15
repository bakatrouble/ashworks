//! Builder-phase attribute/context rules (`AbstractBuilder` /
//! `TextParser` parity): `@` directives, two-way effect bindings,
//! state-filter bindings, `Vector` fixed bindings, plus the
//! empty-handler and deprecated-type warnings. Runs in `parse1`
//! before embedding/binding validation (the builder rejects these).

use std::collections::HashMap;

use flex_mxml::dom::{Attribute, Document, Node, Tag};
use flex_mxml::r#gen::{ComponentInfo, PackageClassCheck, ValidationError};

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
    super::mxml_syntax_checks::check_root_positions(doc, &mut out);
    let mut gathered = super::states_checks::Gathered::default();
    let root_class_info = super::mxml_model::root_tag(doc)
        .and_then(|tag| class_info(tag, tables, cache, check, views));
    let root_info = root_class_info.as_ref().map(|(_, info)| info.clone());
    // Misplaced declarations under a default-property-less root
    // (`DocumentChildNodeHandler.nestedDeclaration`,
    // `DocumentBuilder.java:666-711`): the builder logs these in
    // parse1, ahead of the ASC passes that type-check binding
    // chains, so the placement diagnostic wins over downstream
    // typing errors. Shared rule with the generator's root walk
    // (`flex_mxml::gen::no_default_root_errors`).
    if let Some((root_class, info)) = &root_class_info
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
                    .or_else(|| crate::resolve::component_info(tables, cache, q))
            },
        ));
    }
    // Language prefix for `<fx|mx:Kind>` error images: the prefix
    // bound to the document language namespace (`MxmlScanner`
    // startPrefixMapping order); `fx`/`mx` defaults by version.
    let lang_prefix = doc
        .language_namespace
        .as_deref()
        .and_then(|uri| {
            doc.prefix_ns
                .iter()
                .find(|(_, u)| u == uri)
                .map(|(p, _)| p.clone())
        })
        .unwrap_or_else(|| {
            if doc.language_namespace.as_deref() == Some("http://www.adobe.com/2006/mxml") {
                "mx".to_string()
            } else {
                "fx".to_string()
            }
        });
    let mut declared_states = Vec::new();
    super::mxml_object_checks::declared_state_names(&doc.root, &mut declared_states);
    walk(
        &doc.root,
        &WalkCtx {
            tables,
            cache,
            check,
            views,
            root_info,
            lang_prefix,
            declared_states,
        },
        None,
        false,
        &mut out,
        &mut warnings,
        &mut gathered,
    );
    super::states_checks::check_state_filters(&gathered, &mut out);
    super::states_checks::check_reparents(&gathered, &mut out);
    (out, warnings)
}

pub(super) struct WalkCtx<'a> {
    pub(super) tables: &'a AbcMemberTables<'a>,
    pub(super) cache: &'a AbcCache,
    pub(super) check: Option<&'a PackageClassCheck>,
    pub(super) views: &'a HashMap<String, ComponentInfo>,
    /// Merged view of the document root class (inherited-property
    /// initialization checks).
    pub(super) root_info: Option<ComponentInfo>,
    /// Document language prefix (`fx` 2009 / `mx` 2006) for error
    /// tag images.
    pub(super) lang_prefix: String,
    /// Document state names (pre-scan for `fx:Object` scoped children).
    pub(super) declared_states: Vec<String>,
}

impl WalkCtx<'_> {
    pub(super) fn info(&self, tag: &Tag) -> Option<(String, ComponentInfo)> {
        class_info(tag, self.tables, self.cache, self.check, self.views)
    }
}

fn walk(
    node: &Node,
    ctx: &WalkCtx<'_>,
    parent: Option<&(String, ComponentInfo)>,
    parent_is_object: bool,
    out: &mut Vec<ValidationError>,
    warnings: &mut Vec<(u32, String)>,
    gathered: &mut Gathered,
) {
    // Visual-parent context for the repeater rule below: only a
    // non-property element component parents visual children
    // (`processVisualChild`, `ComponentBuilder.java:558-575`);
    // declarations/state subtrees reset it.
    let mut child_parent: Option<(String, ComponentInfo)> = None;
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
            let info_pair = ctx.info(tag);
            // Class-level `[Deprecated]` on the element type.
            if let Some((class, info)) = &info_pair
                && let Some(deprecated) = &info.deprecated
            {
                let name = class.rsplit('.').next().unwrap_or(class);
                warnings.push((tag.line, deprecated.warning_text(name)));
            }
            // `RepeatersRequireHaloContainerParent`
            // (`ComponentBuilder.java:569-572,1063-1065`): a repeater
            // visual child needs `isContainer(parent)`
            // (`StandardDefs.java:762-767`: `IContainer` or a
            // repeater itself).
            if let (Some((pclass, pinfo)), Some((class, info))) = (parent, &info_pair)
                && flex_mxml::r#gen::is_assignable_to(class, Some(info), "mx.core.Repeater")
                && !flex_mxml::r#gen::is_assignable_to(pclass, Some(pinfo), "mx.core.IContainer")
                && !flex_mxml::r#gen::is_assignable_to(pclass, Some(pinfo), "mx.core.Repeater")
            {
                out.push(ValidationError {
                    line: tag.line,
                    message: "Repeaters require a Halo container based parent.".to_string(),
                });
            }
            if !tag.local.starts_with(|c: char| c.is_ascii_lowercase()) {
                child_parent = info_pair;
            }
            // State filters on `fx:Object` property elements are never
            // processed by the builder (the element routes unknown or
            // dynamic first, `ComponentBuilder.java:665-708`), so they
            // do not enter the state-filter census.
            if !parent_is_object {
                super::states_checks::gather_element(tag, attributes, gathered);
            }
            super::mxml_object_checks::check_object_node(node, ctx, out);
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
        node if super::mxml_syntax_checks::check_syntax_node(
            node,
            &ctx.lang_prefix,
            out,
            gathered,
        ) => {}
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
            super::mxml_vector_checks::check_vector(attributes, children, *line, ctx, out);
        }
        Node::Xml {
            attributes,
            children,
            line,
        } => {
            super::mxml_vector_checks::check_xml(attributes, children, *line, ctx, out);
        }
        node @ (Node::Model { .. }
        | Node::HttpService { .. }
        | Node::Operation { .. }
        | Node::Method { .. }) => {
            super::mxml_model_checks::check_service_node(node, out);
        }
        _ => {}
    }
    let self_is_object = matches!(node, Node::Component { tag, .. } if super::mxml_object_checks::is_object_literal(tag));
    for child in children_of(node) {
        walk(
            child,
            ctx,
            child_parent.as_ref(),
            self_is_object,
            out,
            warnings,
            gathered,
        );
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
