//! Unified MXML builder dispatch (`flex2.compiler.mxml.builder.*`):
//! `AbstractBuilder.processPropertyText` (AbstractBuilder.java:356-390)
//! single-initializer/usage messages,
//! `processRValueNodes` compatibility (AbstractBuilder.java:917-970,
//! `TypeCompatibility.java:72-124`), `processStateAttributes`
//! (AbstractBuilder.java:440-506), `DeclarationHandler.invoke`
//! (DeclarationHandler.java:81-129) scoped-name handling in
//! `ComponentAttributeHandler.invoke` (ComponentBuilder.java:385-422),
//! and `DocumentBuilder` root handling (`parseRootAttributes`
//! DocumentBuilder.java:944-1180, `checkInvalidRootAttributes`
//! DocumentBuilder.java:1354-1376, `generateLoaderInfo`
//! DocumentBuilder.java:1253-1273 via `rootPostProcess` :1242-1251).
//! Emission stays in the factory/descriptor emitters; the decisions
//! here are the shared builder rules they all consult.

use crate::dom::{Attribute, Node};

use super::model::ValidationError;

/// Direct children of a container node (empty for leaves), for the
/// group/metadata scans below.
pub(crate) fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::HttpService { children, .. } => children,
        _ => &[],
    }
}

/// Whether any `fx:Metadata` text contains `[Frame`
/// (`DocumentBuilder.analyze(MetaDataNode)`,
/// DocumentBuilder.java:226-238: user `[Frame]` metadata suppresses
/// loader generation in `rootPostProcess`).
#[must_use]
pub(crate) fn subtree_has_frame_metadata(node: &Node) -> bool {
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        if let Node::Metadata { text, .. } = node
            && text.contains("[Frame")
        {
            return true;
        }
        stack.extend(children_of(node).iter());
    }
    false
}

/// `TextParser.analyzeScopedName` (TextParser.java:1141-1146) split
/// semantics via the shared `values::text_parser` port: Java
/// `String.split` drops trailing empty fields, so a valid scoped
/// name has exactly two fields after that drop.
#[must_use]
pub(crate) fn analyze_scoped_java(name: &str) -> Option<(String, String)> {
    super::values::analyze_scoped_name(name).map(|(b, s)| (b.to_string(), s.to_string()))
}

/// `@Clear()` directive text (`AbstractBuilder.TextValueParser.clear`,
/// AbstractBuilder.java:162-166, via `TextParser.parseAtFunction`):
/// `@Clear` with empty (whitespace-only) parameters.
#[must_use]
pub(crate) fn is_at_clear(text: &str) -> bool {
    let text = text.trim();
    text.strip_prefix("@Clear(")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|params| params.trim().is_empty())
}

/// Whole-value two-way binding (`@{expr}`), the
/// `BindingExpression.isTwoWayPrimary` shape rejected for styles and
/// effects (AbstractBuilder.java:648-655, :695-700).
#[must_use]
pub(crate) fn is_two_way_primary(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("@{") && text[2..].contains('}')
}

/// Language (special) attribute bases that may not carry a state scope
/// (`ComponentBuilder.isSpecialAttribute`, ComponentBuilder.java:
/// 849-877, version >= 4 set minus `id` handling shared with it).
#[must_use]
pub(crate) fn is_language_special(base: &str) -> bool {
    matches!(
        base,
        "id" | "includeIn" | "excludeFrom" | "itemCreationPolicy" | "itemDestructionPolicy"
    )
}

/// Outcome of the `ComponentAttributeHandler.invoke` scoped-name
/// gate (ComponentBuilder.java:385-422). `Malformed` is the
/// `analyzeScopedName == null` arm, whose diagnostic is the caller's
/// `unknownAttributeError` (namespace/class shaped), so it carries no
/// message of its own.
pub(crate) enum ScopedCheck {
    Unscoped,
    Valid(String, String),
    Malformed,
    Error(ValidationError),
}

/// State resolution follows `MxmlDocument.validateState`
/// (MxmlDocument.java:1088-1096) over declared names plus group names
/// (`stateGroups=` members from the states pre-scan);
/// language attributes may not be state-specific
/// (`InvalidStateSpecificValue`, ComponentBuilder.java:395-400).
pub(crate) fn check_scoped_name(
    name: &str,
    line: u32,
    is_2006: bool,
    declared: &[String],
    groups: &[(String, Vec<String>)],
) -> ScopedCheck {
    if !name.contains('.') {
        return ScopedCheck::Unscoped;
    }
    let error = |message: String| ScopedCheck::Error(ValidationError { line, message });
    if is_2006 {
        return error(format!(
            "State-specific property syntax '{name}' is unsupported for MXML language versions earlier than 2009."
        ));
    }
    let Some((base, state)) = analyze_scoped_java(name) else {
        return ScopedCheck::Malformed;
    };
    if !declared.iter().any(|s| s == &state) && !groups.iter().any(|(name, _)| name == &state) {
        return error(format!(
            "State '{state}' was referenced without being declared."
        ));
    }
    if is_language_special(&base) {
        return error(format!(
            "Cannot specify state-specific value for MXML language attribute '{base}'."
        ));
    }
    ScopedCheck::Valid(base, state)
}

/// `AbstractBuilder.ensureSingleInitializer` message
/// (AbstractBuilder.java:570-588; `compiler_en.properties:240-241`).
#[must_use]
pub(crate) fn multiple_property_message(
    name: &str,
    class: &str,
    is_default_property: bool,
) -> String {
    if is_default_property {
        format!(
            "Multiple initializers for property '{name}'. (note: '{name}' is the default property of '{class}')."
        )
    } else {
        format!("Multiple initializers for property '{name}'.")
    }
}

pub(crate) fn attr_value<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

/// Binding values on parsed root attributes are rejected by
/// `RootAttributeParser.bindingExpression`
/// (DocumentBuilder.java:1229-1233): the shared message.
pub(crate) const ROOT_BINDING_MESSAGE: &str = "Data binding expression not allowed here.";
