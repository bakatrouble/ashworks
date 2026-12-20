//! MXML attribute/initializer validation against the component model.
//!
//! Java counterpart: the `DeclarationHandler.invoke`
//! (DeclarationHandler.java:81-129) resolution order driven through
//! `AbstractBuilder.processPropertyText` (AbstractBuilder.java:356-390),
//! `processStyleText` (:636-688), `processEffectText` (:695-727),
//! `processStateAttributes` (:440-506), and the `processRValueNodes`
//! compatibility dispatch (:917-970, :1203-1277). The unified helpers
//! live in `builder_dispatch`; this file keeps the per-element ledger
//! (single-initializer sets) that Java's `Model` maps provide.

use std::collections::HashSet;

use super::builder_dispatch::{
    ScopedCheck, check_scoped_name, is_language_special, is_two_way_primary,
    multiple_property_message,
};
use super::builder_state::state_attr_errors;
use super::manifest::{EVENT_ATTRS, is_state_companion, is_state_filter};
use super::model::{ComponentInfo, ComponentModel, ValidationError};
use super::values::{analyze_scoped_name, is_binding_value};
use crate::dom::{Attribute, Node, Tag};

/// Per-element initializer ledger plus the class view: attribute, named
/// and default-content checks record here and push diagnostics.
pub(crate) struct ElementValidator<'a> {
    pub(crate) model: &'a dyn ComponentModel,
    pub(crate) class: String,
    pub(crate) info: ComponentInfo,
    pub(crate) line: u32,
    pub(crate) is_2006: bool,
    pub(crate) state_names: &'a [String],
    pub(crate) state_groups: &'a [(String, Vec<String>)],
    pub(crate) prefix_ns: &'a [(String, String)],
    /// The validated element's own namespace URI (qualified-attribute
    /// resolution, `ComponentBuilder.qualifiedAttribute`).
    pub(crate) element_ns: String,
    /// The document language namespace URI.
    pub(crate) language_ns: String,
    pub(crate) props: HashSet<String>,
    pub(crate) styles: HashSet<String>,
    pub(crate) effects: HashSet<String>,
    pub errors: Vec<ValidationError>,
}

impl<'a> ElementValidator<'a> {
    /// `None` when there is no type information (validation stays silent).
    #[expect(
        clippy::too_many_arguments,
        reason = "validator threads the document state context beside the class view"
    )]
    pub fn new(
        model: &'a dyn ComponentModel,
        class: &str,
        line: u32,
        is_2006: bool,
        state_names: &'a [String],
        state_groups: &'a [(String, Vec<String>)],
        prefix_ns: &'a [(String, String)],
        element_ns: &str,
        language_ns: &str,
    ) -> Option<Self> {
        let info = model.component_info(class)?;
        Some(ElementValidator {
            model,
            class: class.to_string(),
            info,
            line,
            is_2006,
            state_names,
            state_groups,
            prefix_ns,
            element_ns: element_ns.to_string(),
            language_ns: language_ns.to_string(),
            props: HashSet::new(),
            styles: HashSet::new(),
            effects: HashSet::new(),
            errors: Vec::new(),
        })
    }

    pub(crate) fn err(&mut self, line: u32, message: String) {
        self.errors.push(ValidationError { line, message });
    }

    /// Validate one attribute in document order. Scope dispatch mirrors
    /// `ComponentAttributeHandler.invoke` (ComponentBuilder.java:
    /// 385-422) over `DeclarationHandler.invoke` resolution (event,
    /// property, effect, style, dynamic, unknown); enumeration and
    /// dynamic targets need harvested model data the port lacks yet.
    #[expect(
        clippy::too_many_lines,
        reason = "mirrors the reference invoke dispatch order in one walk"
    )]
    pub fn attribute(&mut self, attr: &Attribute) {
        if attr.name == "id" || attr.name == "implements" {
            return;
        }
        // Scoped `@Clear()` → `AtClear` any type (TextParser.java:1035-1038).
        // State filters/companions are element-level (`processStateAttributes`,
        // validated in `validate_element`); 2006 documents resolve them
        // as ordinary attributes on the descriptor path instead.
        // Binding syntax is not parsed by `check_prop_value` (it returns
        // before scalar checks), but Java's `checkPropertyUsage` read-only
        // and single-initializer checks still apply — keep those here.
        if (analyze_scoped_name(&attr.name).is_some() && attr.value.trim() == "@Clear()")
            || is_state_filter(&attr.name)
            || is_state_companion(&attr.name)
        {
            return;
        }
        // Qualified-attribute resolution (`AttributeHandler.invoke`
        // :54-68 + `ComponentBuilder.qualifiedAttribute` :289-315 +
        // `isSpecialAttribute` :849-881), version >= 4 only: a
        // language-namespace name is special (silently consumed) or
        // unknown; a node-namespace name resolves by local part as an
        // ordinary initializer; any other namespace is a private
        // annotation and is ignored. Unresolved prefixes keep the raw
        // name for the unknown-attribute diagnostic below.
        let mut lookup: &str = &attr.name;
        if !self.is_2006
            && let Some((prefix, local)) = attr.name.split_once(':')
            && !prefix.is_empty()
        {
            let uri: String = self
                .prefix_ns
                .iter()
                .find(|(p, _)| p == prefix)
                .map_or_else(String::new, |(_, uri)| uri.clone());
            if !uri.is_empty() {
                if uri == self.language_ns {
                    if is_language_special(local) {
                        return;
                    }
                    if self.info.is_excluded(local, "style") {
                        self.err(
                            self.line,
                            format!("The style '{local}' is excluded by type '{}'.", self.class),
                        );
                    } else {
                        self.err(
                            self.line,
                            format!(
                                "Cannot resolve attribute '{local}' in namespace '{uri}' for component type {}.",
                                self.class
                            ),
                        );
                    }
                    return;
                }
                if uri == self.element_ns {
                    lookup = local;
                } else {
                    return;
                }
            }
        }
        let binding = is_binding_value(&attr.value);
        let mut state_specific = false;
        let resolved_base;
        let base: &str = match check_scoped_name(
            lookup,
            self.line,
            self.is_2006,
            self.state_names,
            self.state_groups,
        ) {
            ScopedCheck::Unscoped => lookup,
            ScopedCheck::Valid(base, _state) => {
                state_specific = true;
                resolved_base = base;
                &resolved_base
            }
            ScopedCheck::Malformed => {
                // `analyzeScopedName` null arm: unknown attribute.
                let message = super::model::unknown_attribute_message(
                    &attr.name,
                    self.prefix_ns,
                    &self.class,
                );
                self.err(self.line, message);
                return;
            }
            ScopedCheck::Error(error) => {
                self.errors.push(error);
                return;
            }
        };
        // Events resolve first (`DeclarationHandler.java:85-91`).
        if EVENT_ATTRS.contains(&base) || self.info.events.contains(base) {
            // `processEventText` (AbstractBuilder.java:605-618): @Clear
            // is only for state-specific events.
            if attr.value == "@Clear()" && !state_specific {
                self.err(
                    self.line,
                    "@Clear may only be used with state-specific properties.".to_string(),
                );
            }
            return;
        }
        if let Some(prop) = self.info.properties.get(base).cloned() {
            if !state_specific && !self.props.insert(base.to_string()) {
                let message = multiple_property_message(
                    base,
                    &self.class,
                    self.info.default_property.as_deref() == Some(base),
                );
                self.err(self.line, message);
                return;
            }
            self.check_prop_value(
                base,
                &prop,
                attr.value.trim(),
                self.line,
                state_specific,
                binding,
            );
            return;
        }
        if self.info.effects.contains(base) {
            if !state_specific && !self.effects.insert(base.to_string()) {
                self.err(
                    self.line,
                    format!("Multiple initializers for effect '{base}'."),
                );
                return;
            }
            // `processEffectText` two-way rejection (:695-700).
            if binding && is_two_way_primary(&attr.value) {
                self.err(
                    self.line,
                    format!("Initializer for '{base}': two-way data binding expression not allowed here."),
                );
            }
            return;
        }
        if self.info.styles.contains_key(base) {
            if self.info.is_excluded(base, "style") {
                self.err(
                    self.line,
                    format!("The style '{base}' is excluded by type '{}'.", self.class),
                );
                return;
            }
            if !state_specific && !self.styles.insert(base.to_string()) {
                self.err(
                    self.line,
                    format!("Multiple initializers for style '{base}'."),
                );
                return;
            }
            self.check_style_value(base, attr.value.trim(), self.line, state_specific, binding);
            return;
        }
        if self.info.methods.contains(base) {
            return;
        }
        let name = if state_specific { base } else { &attr.name };
        let message = super::model::unknown_attribute_message(name, self.prefix_ns, &self.class);
        self.err(self.line, message);
    }

    /// Resolve a default/named child tag to its class for assignability.
    pub(crate) fn model_child_class(&self, tag: &Tag) -> Option<String> {
        let class = super::manifest::resolve_tag_class(tag, None)?;
        if class == "Object" || class == "Array" {
            return None;
        }
        self.model.class_exists(&class).then_some(class)
    }

    /// Whether `child` is assignable to `expected`: identity, `*`,
    /// `Object`, or a chain ancestor.
    pub(crate) fn assignable(&self, child: &str, expected: &str) -> bool {
        if expected == "*" || expected == "Object" || child == expected {
            return true;
        }
        let Some(info) = self.model.component_info(child) else {
            return true;
        };
        info.ancestors.contains(expected)
    }
}

/// Text-only child content (`getTextContent`, AbstractBuilder.java:
/// 756-762): every child is a text run; joined verbatim.
pub(crate) fn text_content(children: &[Node]) -> Option<String> {
    let mut text = String::new();
    let mut seen = false;
    for child in children {
        match child {
            Node::Text(run) => {
                seen = true;
                text.push_str(run);
            }
            _ => return None,
        }
    }
    seen.then_some(text)
}

impl super::Codegen<'_> {
    /// Reference builder validation for one component element:
    /// `processStateAttributes` first (ComponentBuilder.java:891 via
    /// `processSpecialAttributes` :195-205), then attribute, named and
    /// default-content initializers via `DeclarationHandler.invoke`.
    pub(crate) fn validate_element(
        &mut self,
        class: &str,
        line: u32,
        element_ns: &str,
        attributes: &[Attribute],
        children: &[Node],
    ) {
        let Some(model) = self.opts.component_model.clone() else {
            return;
        };
        let Some(mut checks) = super::validate::ElementValidator::new(
            model.as_ref(),
            class,
            line,
            self.is_2006,
            &self.state_names,
            &self.state_groups,
            &self.prefix_ns,
            element_ns,
            &self.language_ns,
        ) else {
            return;
        };
        if !self.is_2006 {
            checks.errors.extend(state_attr_errors(
                attributes,
                line,
                &self.state_names,
                &self.state_groups,
                true,
            ));
        }
        for attr in attributes {
            checks.attribute(attr);
        }
        let mut defaults: Vec<&Node> = Vec::new();
        for child in children {
            match child {
                Node::Component { tag, children, .. } if Self::is_named_property(child) => {
                    checks.named_child(tag, children);
                }
                Node::State { .. } => {}
                // Text runs are default-property initializers too
                // (`processPropertyNodes`, AbstractBuilder.java:917-970):
                // keep them for `default_content`'s per-run checks.
                _ => defaults.push(child),
            }
        }
        checks.default_content(line, &defaults);
        self.validation_errors.extend(checks.errors);
    }
}
