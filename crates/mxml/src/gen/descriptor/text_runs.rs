//! Descriptor text-run handling: a component's character-data
//! children become its default property's initializer.
//!
//! Java rule (`ChildNodeHandler.java:124-135`): a CDATA child goes
//! to the default-property collection when the parent type has a
//! `[DefaultProperty]` (`TypeTable.java:610-622`, harvested metadata
//! inherited through superclasses); the collected nodes then take
//! `processPropertyNodes` (`AbstractBuilder.java:754-759`): a single
//! CDATA node is a text initializer for the property (parsed as the
//! property type, `TextParser.java:386-473`), and an Array-typed
//! property coerces text nodes to string elements
//! (`OkCoerceToArray`, `AbstractBuilder.java:949-955`). With no
//! default property the child takes the `textContent()` arm
//! (`ComponentBuilder.java:647-661`) instead — see
//! [`TextDefault::NoDefault`].
//!
//! Resolution mirrors the harvest: the component model's
//! `default_property` first, then the framework `[DefaultProperty]`
//! table ([`super::super::explicit_states::framework_default_property`],
//! each entry cited to its `.as` annotation). No class-name list is
//! consulted: the mx text classes carry no `[DefaultProperty]` in
//! the SDK and so resolve to `NoDefault`, exactly like the
//! reference. When neither source yields a property the fallback is
//! graceful: no entry is emitted.
//!
//! Known simplifications (documented, general): runs are trimmed
//! and joined with one space, matching the factory path (the port's
//! DOM text nodes carry no in-CDATA flag, so the
//! collapse-vs-verbatim split of `TextParser.java:724-729` is not
//! modeled); mixed text+element default content keeps the
//! reference's error arms for the validation walk, and a deferred
//! (`IDeferredInstance`) array property wraps text items inline
//! rather than through a creator function.

use super::super::Codegen;
use super::super::explicit_states::text_default_target;
use super::super::model::{ComponentInfo, ValidationError};
use crate::dom::{Attribute, Node};

/// How one descriptor node's text runs map onto its default
/// property (`ChildNodeHandler.java:124-135`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TextDefault {
    /// No `[DefaultProperty]` from either source: the builder's
    /// `textContent()` arm applies (mixed-content and
    /// text-as-type errors live with the validation walk).
    NoDefault,
    /// Text runs with element siblings: the mixed default-content
    /// combination takes the rvalue compatibility dispatch
    /// (`AbstractBuilder.java:761-776`); descriptor emission keeps
    /// the element items only.
    Mixed,
    /// A scalar (String/Object/unknown-typed) default property:
    /// `prop: "joined text"` as (prop, quoted value tokens).
    Scalar((String, genco_lang_as3::Tokens)),
    /// An Array-typed default property: each run is one string
    /// element (`OkCoerceToArray`).
    ArrayItems(Vec<genco_lang_as3::Tokens>),
}

/// Resolve the text-run disposition for descriptor node `class`
/// whose text runs were collected in document order. `has_elements`
/// marks non-text default content (element items or descriptor
/// children) beside the runs.
pub(super) fn descriptor_text_default(
    class: &str,
    info: Option<&ComponentInfo>,
    texts: &[String],
    has_elements: bool,
) -> TextDefault {
    if texts.is_empty() {
        return TextDefault::NoDefault;
    }
    let Some((prop, is_array)) = text_default_target(class, info) else {
        return TextDefault::NoDefault;
    };
    if has_elements {
        return TextDefault::Mixed;
    }
    if is_array {
        TextDefault::ArrayItems(
            texts
                .iter()
                .map(|t| super::super::genco_render::quoted(t))
                .collect(),
        )
    } else {
        TextDefault::Scalar((prop, super::super::genco_render::quoted(&texts.join(" "))))
    }
}

/// Builder diagnostics for one descriptor node's text runs,
/// mirroring the factory validator's arms
/// (`validate_text::check_text_content`): descriptor children never
/// reach `validate_element`, so the same `ChildNodeHandler` rules
/// are enforced here — no-default mixed/attribute/text-as-type
/// errors (`ComponentBuilder.java:647-661,768-782`), deferred
/// single-text rejection (`TextParser.java:459-468`), and
/// per-node `DefaultPropertyNotMultiple` for scalar defaults
/// (`AbstractBuilder.java:1181-1196,1242-1255`). No harvested info
/// → no diagnostics (the graceful no-model fallback); scalar text
/// *parse* checks stay with the validator (documented gap).
/// `child_count` counts flattened DOM children; `line` is the
/// parent tag line (DOM text nodes carry no line of their own).
pub(crate) fn check_descriptor_text_runs(
    class: &str,
    info: Option<&ComponentInfo>,
    attributes: &[Attribute],
    line: u32,
    child_count: usize,
    texts: &[String],
) -> Vec<ValidationError> {
    if texts.is_empty() {
        return Vec::new();
    }
    let Some(info) = info else {
        return Vec::new();
    };
    let err = |message: String| ValidationError { line, message };
    let Some(prop) = info.default_property.clone() else {
        if super::super::explicit_states::framework_default_property(class).is_some() {
            return Vec::new();
        }
        if child_count > 1 {
            return vec![err("Mixed content not allowed here.".to_string())];
        }
        if attributes
            .iter()
            .any(|a| a.name != "id" && info.properties.contains_key(&a.name))
        {
            return vec![err(
                "Component may not have both a text initializer and attributes.".to_string(),
            )];
        }
        return vec![err(format!(
            "Initializer for '{class}': values of type {class} cannot be represented in text."
        ))];
    };
    let ty = info
        .properties
        .get(&prop)
        .and_then(|p| p.type_name.as_deref());
    let deferred = matches!(
        ty,
        Some("mx.core.IDeferredInstance" | "mx.core.ITransientDeferredInstance")
    );
    if child_count == 1 {
        if deferred {
            return vec![err(format!(
                "Initializer for '{prop}': cannot parse value of type {} from text '{}'.",
                ty.unwrap_or_default(),
                texts[0].trim()
            ))];
        }
        return Vec::new();
    }
    if !deferred && ty.is_some_and(|t| t != "Array") {
        return (0..child_count)
            .map(|_| {
                err(format!(
                    "Multiple initializer values for default property, '{prop}', of type '{}'.",
                    ty.unwrap_or_default()
                ))
            })
            .collect();
    }
    Vec::new()
}

/// Fold [`descriptor_text_default`] into the descriptor children's
/// accumulators: Array-typed runs extend `default_items` (the
/// caller's wrap/deferred logic then runs as for element items),
/// scalar properties return their `prop: "text"` entry. `None` for
/// the no-default and mixed dispositions.
pub(super) fn apply_text_default(
    class: &str,
    info: Option<&ComponentInfo>,
    texts: &[String],
    has_elements: bool,
    default_items: &mut Vec<genco_lang_as3::Tokens>,
) -> Option<(String, genco_lang_as3::Tokens)> {
    match descriptor_text_default(class, info, texts, has_elements) {
        TextDefault::ArrayItems(items) => {
            default_items.extend(items);
            None
        }
        TextDefault::Scalar(entry) => Some(entry),
        TextDefault::NoDefault | TextDefault::Mixed => None,
    }
}

impl Codegen<'_> {
    /// Root character data (`DocumentChildNodeHandler` extends
    /// `ComponentChildNodeHandler`, `DocumentBuilder.java:604`):
    /// the same text arms as nested components, counted over
    /// text runs plus non-named component children.
    pub(crate) fn check_root_text_runs(
        &mut self,
        super_class: &str,
        root_info: Option<&ComponentInfo>,
        attributes: &[Attribute],
        children: &[Node],
        line: u32,
    ) {
        let texts: Vec<String> = children
            .iter()
            .filter_map(|c| match c {
                Node::Text(t) if !t.trim().is_empty() => Some(t.trim().to_string()),
                _ => None,
            })
            .collect();
        if texts.is_empty() {
            return;
        }
        let dp_total = children
            .iter()
            .filter(|c| match c {
                Node::Text(t) => !t.trim().is_empty(),
                Node::Component { tag, .. } => !super::super::manifest::is_named_property_tag(tag),
                _ => false,
            })
            .count();
        self.validation_errors.extend(check_descriptor_text_runs(
            super_class,
            root_info,
            attributes,
            line,
            dp_total,
            &texts,
        ));
    }
}

/// One-call resolution for the descriptor children walk: builder
/// diagnostics for the runs plus the scalar default-property
/// entry (Array runs extend `default_items` in place).
#[expect(
    clippy::too_many_arguments,
    reason = "threads the walk accumulators beside the run context"
)]
pub(super) fn resolve_text_runs(
    class: &str,
    info: Option<&ComponentInfo>,
    attributes: &[Attribute],
    line: u32,
    child_count: usize,
    texts: &[String],
    has_elements: bool,
    default_items: &mut Vec<genco_lang_as3::Tokens>,
    validation_errors: &mut Vec<ValidationError>,
) -> Option<(String, genco_lang_as3::Tokens)> {
    validation_errors.extend(check_descriptor_text_runs(
        class,
        info,
        attributes,
        line,
        child_count,
        texts,
    ));
    apply_text_default(class, info, texts, has_elements, default_items)
}

/// Declared ids in a default-content subtree, document order, deduped
/// (`ValueInitializer.collectDeclarations`, ValueInitializer.java:652-669).
pub(super) fn collect_declared_ids(
    codegen: &super::super::Codegen<'_>,
    node: &Node,
    out: &mut Vec<String>,
) {
    let attrs = match node {
        Node::Component { attributes, .. }
        | Node::Application { attributes, .. }
        | Node::Anonymous { attributes, .. } => Some(attributes),
        _ => None,
    };
    if let Some(attrs) = attrs
        && let Some(id) = codegen.id_value(attrs)
        && !out.contains(&id)
    {
        out.push(id);
    }
    for child in super::super::builder_dispatch::children_of(node) {
        collect_declared_ids(codegen, child, out);
    }
}
