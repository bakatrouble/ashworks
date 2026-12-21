//! MXML 4 attribute filtering shared by the factory path.
//!
//! Java: `ComponentBuilder.qualifiedAttribute`. A prefixed attribute whose
//! namespace is neither the document language namespace nor the component
//! node's own namespace is a private annotation: the builder ignores it
//! (e.g. `xml:space`, which SAX binds to the builtin XML namespace without
//! a `startPrefixMapping` event). Unresolved prefixes are kept so they
//! still reach the unknown-attribute diagnostic.

use crate::dom::{Attribute, Tag};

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

/// Resolved dispatch name for one attribute
/// (`ComponentBuilder.qualifiedAttribute`, ComponentBuilder.java:
/// 289-315, via `AttributeHandler.invoke`, AttributeHandler.java:
/// 38-69): `(effective name, special-eligible)`, or `None` for a
/// foreign-namespace annotation the builder ignores. Qualified in
/// the language namespace: special attributes resolve by local part
/// with special eligibility. Qualified in the element's own
/// namespace: resolves by local part as an ordinary initializer
/// (`s:id` assigns the `id` property, it does not register it).
/// 2006 documents and unresolved prefixes keep the raw name (the
/// validation diagnostic owns them).
pub(crate) fn effective_attr_name(
    attr: &Attribute,
    prefix_ns: &[(String, String)],
    element_ns: &str,
    language_ns: &str,
    is_2006: bool,
) -> Option<(String, bool)> {
    let Some((prefix, local)) = attr.name.split_once(':') else {
        return Some((attr.name.clone(), true));
    };
    if prefix.is_empty() || is_2006 {
        return Some((attr.name.clone(), false));
    }
    let uri = prefix_ns
        .iter()
        .find(|(p, _)| p == prefix)
        .map_or("", |(_, uri)| uri.as_str());
    if uri.is_empty() {
        return Some((attr.name.clone(), false));
    }
    if uri == language_ns {
        Some((local.to_string(), true))
    } else if uri == element_ns {
        Some((local.to_string(), false))
    } else {
        None
    }
}

impl Codegen<'_> {
    /// Short type name for `TagN` numbering (`Button`, `Array`, `Object`).
    pub(crate) fn short_name(tag: &Tag) -> String {
        if super::super::manifest::is_object_literal(tag) {
            return "Object".to_string();
        }
        tag.local.clone()
    }

    /// Class name for a value's return type (`Object` for `fx:Object`,
    /// `Array` for `fx:Array`, the component class otherwise).
    pub(crate) fn value_class(&self, tag: &Tag) -> Option<String> {
        super::super::manifest::resolve_tag_class(tag, self.opts.package_classes.as_ref())
    }

    /// Split attributes into properties, events, and styles (mirroring
    /// the descriptor section order), collecting bindings and deferring
    /// state filters. Called from `fn_body`; lives here (not in
    /// `validate.rs`) to keep the validation file under the line cap.
    #[expect(
        clippy::too_many_arguments,
        reason = "attribute split threads the component view alongside the collected property/event/style sinks"
    )]
    pub(crate) fn split_attributes<'b>(
        &mut self,
        _class: &str,
        member: Option<&str>,
        attributes: &'b [Attribute],
        element_ns: &str,
        line: u32,
        lines: &mut Vec<genco_lang_as3::Tokens>,
        props: &mut Vec<(String, &'b Attribute)>,
        events: &mut Vec<(String, &'b Attribute)>,
        styles: &mut Vec<(String, &'b Attribute)>,
        info: Option<&ComponentInfo>,
    ) {
        for attr in attributes {
            // Qualified-attribute resolution (`qualifiedAttribute`):
            // foreign annotations drop, node-namespace names dispatch
            // by local part, language-namespace specials keep their
            // special handling.
            let Some((name, special)) = effective_attr_name(
                attr,
                &self.prefix_ns,
                element_ns,
                &self.language_ns,
                self.is_2006,
            ) else {
                continue;
            };
            if special && (name == "id" || name == "implements") {
                continue;
            }
            if self.is_state_specific_attr(&name) {
                // Registered as a state override by `collect_state_overrides`.
                continue;
            }
            if special && super::super::manifest::is_state_filter(&name) {
                lines.push(super::super::genco_render::raw(&format!(
                    "// state filter {}=\"{}\" deferred (StatesGenerator phase)",
                    name, attr.value
                )));
                continue;
            }
            // `AbstractBuilder.processStateAttributes`
            // (AbstractBuilder.java:440-506) consumes the companion
            // pseudo-attributes (`"auto"` marks the model transient,
            // `"immediate"` registers early init); they never reach
            // the property split.
            if special && super::super::manifest::is_state_companion(&name) {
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
            if super::super::manifest::EVENT_ATTRS.contains(&name.as_str())
                || info.is_some_and(|i| i.events.contains(&name))
            {
                events.push((name, attr));
                continue;
            }
            if is_binding_value(&attr.value) {
                let name_ref = &name;
                let root = member.unwrap_or("temp");
                let dest_root = if root == "temp" { "temp" } else { root };
                if let Some(source) = super::super::values::compose_binding_source(&attr.value) {
                    self.push_attr_binding(
                        super::super::genco_render::raw(&source),
                        genco::quote!($dest_root.$name_ref),
                        false,
                        line,
                    );
                    continue;
                }
                for (source, tw) in extract_binding_sources(&attr.value) {
                    self.push_attr_binding(
                        super::super::genco_render::raw(&source),
                        genco::quote!($dest_root.$name_ref),
                        tw,
                        line,
                    );
                }
                continue;
            }
            // Effect attributes (`[Effect]` names in the harvested
            // table) ride the style bucket: `EffectInitializer`
            // emits `setStyle(name, value)`
            // (`EffectInitializer.java:70`), and the factory closes
            // with `registerEffects([...])`
            // (`ValueInitializer.java:509`). Declaration-handler
            // order is event → property → effect → style
            // (`DeclarationHandler.java:81-129`), so the effect
            // check precedes the style check.
            if info.is_some_and(|info| info.effects.contains(&name))
                || super::super::names::is_style_attr(&name, info)
            {
                styles.push((name, attr));
            } else {
                props.push((name, attr));
            }
        }
    }
}
