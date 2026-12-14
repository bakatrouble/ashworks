//! MXML 4 attribute filtering shared by the factory path.
//!
//! Java: `ComponentBuilder.qualifiedAttribute`. A prefixed attribute whose
//! namespace is neither the document language namespace nor the component
//! node's own namespace is a private annotation: the builder ignores it
//! (e.g. `xml:space`, which SAX binds to the builtin XML namespace without
//! a `startPrefixMapping` event). Unresolved prefixes are kept so they
//! still reach the unknown-attribute diagnostic.

use crate::dom::Attribute;

use super::super::Codegen;
use super::super::model::ComponentInfo;
use super::super::names::MXML_2009;
use super::super::values::{extract_binding_sources, is_binding_value};

/// Whether an id-less component must be promoted to a member: it is a
/// binding endpoint, and `_bindingsSetup` cannot see constructor locals
/// (the reference auto-generates `_Class_TagN`). Event endpoints do NOT
/// promote (the reference wires those through `___Class_TagN_event`).
#[must_use]
pub(crate) fn is_endpoint(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|a| {
        // Event attributes are never binding endpoints (`processEventText`
        // skips the binding check: `AbstractBuilder.java:616-621`), even
        // when the handler body contains `{…}`.
        is_binding_value(&a.value)
            && !super::super::manifest::EVENT_ATTRS.contains(&a.name.as_str())
            && a.name != "id"
            && a.name != "implements"
    })
}

/// Drop foreign-namespace attributes (MXML 4 only; 2006 rejects them
/// downstream instead).
#[must_use]
pub(crate) fn document_attributes(
    attributes: &[Attribute],
    prefix_ns: &[(String, String)],
    is_2006: bool,
    element_ns: &str,
) -> Vec<Attribute> {
    if is_2006 {
        return attributes.to_vec();
    }
    attributes
        .iter()
        .filter(|attr| !is_foreign(attr, prefix_ns, element_ns))
        .cloned()
        .collect()
}

fn is_foreign(attr: &Attribute, prefix_ns: &[(String, String)], element_ns: &str) -> bool {
    let Some((prefix, _local)) = attr.name.split_once(':') else {
        return false;
    };
    if prefix.is_empty() {
        return false;
    }
    let uri = prefix_ns
        .iter()
        .find(|(p, _)| p == prefix)
        .map_or("", |(_, uri)| uri.as_str());
    !uri.is_empty() && uri != element_ns && uri != MXML_2009
}

impl Codegen<'_> {
    /// Split attributes into properties, events, and styles (mirroring
    /// the descriptor section order), collecting bindings and deferring
    /// state filters. Called from `fn_body`; lives here (not in
    /// `validate.rs`) to keep the validation file under the line cap.
    #[allow(
        clippy::too_many_arguments,
        reason = "attribute split threads the component view alongside the collected property/event/style sinks"
    )]
    pub(crate) fn split_attributes<'b>(
        &mut self,
        _class: &str,
        member: Option<&str>,
        attributes: &'b [Attribute],
        lines: &mut Vec<String>,
        props: &mut Vec<&'b Attribute>,
        events: &mut Vec<&'b Attribute>,
        styles: &mut Vec<&'b Attribute>,
        info: Option<&ComponentInfo>,
    ) {
        for attr in attributes {
            if attr.name == "id" || attr.name == "implements" {
                continue;
            }
            if self.is_state_specific_attr(&attr.name) {
                // Registered as a state override by `collect_state_overrides`.
                continue;
            }
            if super::super::manifest::is_state_filter(&attr.name) {
                lines.push(format!(
                    "// state filter {}=\"{}\" deferred (StatesGenerator phase)",
                    attr.name, attr.value
                ));
                continue;
            }
            // `AbstractBuilder.processStateAttributes`
            // (AbstractBuilder.java:440-506) consumes the companion
            // pseudo-attributes (`"auto"` marks the model transient,
            // `"immediate"` registers early init); they never reach
            // the property split.
            if super::super::manifest::is_state_companion(&attr.name) {
                continue;
            }
            // `DeclarationHandler.invoke` (DeclarationHandler.java:81-89)
            // resolves an attribute against `type.getEvent(localPart)`
            // before property/style/effect. The `[Event]` names harvested
            // from SWC metadata (`ComponentInfo.events`) are part of that
            // table: e.g. `mx.states.SetEventHandler` declares
            // `[Event(name="handler", type="Object")]`
            // (SetEventHandler.as:48). Event text never reaches the
            // binding check (`AbstractBuilder.java:616-621`): handler
            // bodies are ActionScript, braces included.
            if super::super::manifest::EVENT_ATTRS.contains(&attr.name.as_str())
                || info.is_some_and(|i| i.events.contains(&attr.name))
            {
                events.push(attr);
                continue;
            }
            if is_binding_value(&attr.value) {
                let root = member.unwrap_or("temp");
                let dest_root = if root == "temp" { "temp" } else { root };
                if let Some(source) = super::super::values::compose_binding_source(&attr.value) {
                    self.push_attr_binding(source, format!("{dest_root}.{}", attr.name), false);
                    continue;
                }
                for (source, tw) in extract_binding_sources(&attr.value) {
                    self.push_attr_binding(source, format!("{dest_root}.{}", attr.name), tw);
                }
                continue;
            }
            if super::super::names::is_style_attr(&attr.name, info) {
                styles.push(attr);
            } else {
                props.push(attr);
            }
        }
    }
}
