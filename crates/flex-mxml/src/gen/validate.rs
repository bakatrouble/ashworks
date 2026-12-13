//! MXML attribute/initializer validation against the component model.
//!
//! Java counterpart: the `DeclarationHandler`/`ComponentBuilder` half of
//! `mxmlc`'s builder — the reference resolves every attribute against the
//! component type (property, effect, style, or an unknown-attribute error)
//! and type-checks initializers (`Number` parsing, percent expressions,
//! `@Embed` on numbers, read-only writes, duplicate initializers, and
//! child/default-content assignability). The lowering previously emitted
//! everything blindly; these checks push positioned diagnostics and leave
//! emission untouched (the compile fails anyway).

use std::collections::HashSet;
use std::fmt::Write as _;

use super::manifest::{EVENT_ATTRS, is_state_filter};
use super::model::{ComponentInfo, ComponentModel, ValidationError};
use super::values::is_binding_value;
use crate::dom::{Attribute, Node, Tag};

/// Per-element initializer ledger plus the class view: attribute, named
/// and default-content checks record here and push diagnostics.
pub(crate) struct ElementValidator<'a> {
    model: &'a dyn ComponentModel,
    class: String,
    info: ComponentInfo,
    line: u32,
    prefix_ns: &'a [(String, String)],
    props: HashSet<String>,
    styles: HashSet<String>,
    effects: HashSet<String>,
    pub errors: Vec<ValidationError>,
}

impl<'a> ElementValidator<'a> {
    /// `None` when there is no type information (validation stays silent).
    pub fn new(
        model: &'a dyn ComponentModel,
        class: &str,
        line: u32,
        prefix_ns: &'a [(String, String)],
    ) -> Option<Self> {
        let info = model.component_info(class)?;
        Some(ElementValidator {
            model,
            class: class.to_string(),
            info,
            line,
            prefix_ns,
            props: HashSet::new(),
            styles: HashSet::new(),
            effects: HashSet::new(),
            errors: Vec::new(),
        })
    }

    fn err(&mut self, line: u32, message: String) {
        self.errors.push(ValidationError { line, message });
    }

    /// Validate one attribute (in document order) and record its
    /// initialization. Binding values, events, ids and state filters keep
    /// their existing paths without validation.
    pub fn attribute(&mut self, attr: &Attribute) {
        if attr.name == "id"
            || attr.name == "implements"
            || is_state_filter(&attr.name)
            || is_state_companion(&attr.name)
        {
            return;
        }
        if is_binding_value(&attr.value) {
            return;
        }
        // State-qualified attributes (`click.b`, `alpha.a`) validate
        // against the base name; the state half belongs to the states
        // phase. Duplicates track the full name (a state override is a
        // separate initializer, never a duplicate).
        let base = attr.name.split('.').next().unwrap_or(&attr.name);
        // `DeclarationHandler.invoke` resolves an attribute against
        // `type.getEvent(localPart)` before property/effect/style
        // (`DeclarationHandler.java:81-89`): consult the harvested
        // `[Event]` names alongside the built-in event table.
        if EVENT_ATTRS.contains(&base) || self.info.events.contains(base) {
            return;
        }
        if let Some(prop) = self.info.properties.get(base).cloned() {
            self.check_prop_value(base, &prop, attr.value.trim());
            self.props.insert(attr.name.clone());
            return;
        }
        if self.info.effects.contains(base) {
            self.effects.insert(attr.name.clone());
            return;
        }
        if self.info.styles.contains_key(base) {
            if self.info.is_excluded(base, "style") {
                self.err(
                    self.line,
                    format!(
                        "The style '{}' is excluded by type '{}'.",
                        attr.name, self.class
                    ),
                );
                return;
            }
            self.styles.insert(attr.name.clone());
            return;
        }
        if self.info.methods.contains(base) {
            return;
        }
        let message =
            super::model::unknown_attribute_message(&attr.name, self.prefix_ns, &self.class);
        self.err(self.line, message);
    }

    /// Value-directed checks for a resolved writable-or-not property.
    fn check_prop_value(&mut self, name: &str, prop: &super::model::PropertyInfo, value: &str) {
        if !prop.writable {
            self.err(self.line, format!("Property '{name}' is read-only."));
            return;
        }
        if value.starts_with("@Embed(") {
            if prop.type_name.as_deref() == Some("Number") {
                self.err(
                    self.line,
                    format!("Initializer for '{name}': @Embed may not be used with type Number."),
                );
            }
            return;
        }
        if value.starts_with("@Resource(") {
            return;
        }
        if value.contains('%') {
            if !valid_percent(value) {
                self.err(
                    self.line,
                    format!("Initializer for '{name}': invalid percentage expression: {value}."),
                );
            } else if !prop.percent_proxy {
                self.err(
                    self.line,
                    format!("Initializer for '{name}': percentages are not allowed here."),
                );
            }
            return;
        }
        if prop.type_name.as_deref() == Some("Number") && value.parse::<f64>().is_err() {
            self.err(
                self.line,
                format!("Initializer for '{name}': cannot parse value of type Number from text '{value}'."),
            );
        }
    }

    /// Validate one named-property child (`<s:label>…</s:label>`): duplicate
    /// detection plus component-child assignability. Text children keep
    /// their existing path without validation.
    pub fn named_child(&mut self, tag: &Tag, children: &[Node]) {
        let name = tag.local.clone();
        if self.info.properties.contains_key(&name) {
            if !self.props.insert(name.clone()) {
                let mut message = format!("Multiple initializers for property '{name}'.");
                if self.info.default_property.as_deref() == Some(&name) {
                    let _ = write!(
                        message,
                        " (note: '{name}' is the default property of '{}').",
                        self.class
                    );
                }
                self.err(tag.line, message);
                return;
            }
            self.check_named_value(tag, &name, children);
            return;
        }
        if self.info.effects.contains(&name) {
            if !self.effects.insert(name.clone()) {
                self.err(
                    tag.line,
                    format!("Multiple initializers for effect '{name}'."),
                );
            }
            return;
        }
        if self.info.styles.contains_key(&name) && !self.styles.insert(name.clone()) {
            self.err(
                tag.line,
                format!("Multiple initializers for style '{name}'."),
            );
        }
        // Unknown named children (bad namespaces, unqualified junk) keep
        // their existing path; only real properties participate.
    }

    /// Type-check a single component child against the named property.
    fn check_named_value(&mut self, tag: &Tag, name: &str, children: &[Node]) {
        let components: Vec<&Tag> = children
            .iter()
            .filter_map(|child| match child {
                Node::Component { tag, .. } => Some(tag),
                _ => None,
            })
            .collect();
        if components.len() != 1 {
            return;
        }
        let Some(expected) = self
            .info
            .properties
            .get(name)
            .and_then(|prop| prop.type_name.clone())
        else {
            return;
        };
        // Array-typed properties wrap any number of children (a single
        // child is auto-wrapped by the builder, e.g. FormItem
        // `helpContent` with one Label).
        if expected == "Array" {
            return;
        }
        let child_tag = components[0];
        let Some(child_class) = self.model_child_class(child_tag) else {
            return;
        };
        if !self.assignable(&child_class, &expected) {
            self.err(
                tag.line,
                format!(
                    "In initializer for '{name}', type {child_class} is not assignable to target type '{expected}'.",
                ),
            );
        }
    }

    /// Validate default-content children: one type error per incompatible
    /// single child, or one error per child when several are present.
    /// Array-typed defaults (`Group.mxmlContent`) and content factories
    /// (applications, skinnable containers) accept any children, so only
    /// plain value-typed defaults are checked.
    pub fn default_content(&mut self, parent_line: u32, children: &[&Node]) {
        let components: Vec<&Tag> = children
            .iter()
            .filter_map(|child| match child {
                Node::Component { tag, .. } => Some(tag),
                _ => None,
            })
            .collect();
        let has_text = children.iter().any(|child| match child {
            Node::Text(text) => !text.trim().is_empty(),
            _ => false,
        });
        if has_text || components.is_empty() {
            return;
        }
        let Some(default) = self.info.default_property.clone() else {
            return;
        };
        let Some(expected) = self
            .info
            .properties
            .get(&default)
            .and_then(|prop| prop.type_name.clone())
        else {
            return;
        };
        if expected == "Array" || super::names::uses_content_factory(Some(&self.info)) {
            return;
        }
        if components.len() > 1 {
            for _ in &components {
                self.err(
                    parent_line,
                    format!(
                        "Multiple initializer values for default property, '{default}', of type '{expected}'.",
                    ),
                );
            }
            return;
        }
        let child_tag = components[0];
        let Some(child_class) = self.model_child_class(child_tag) else {
            return;
        };
        if !self.assignable(&child_class, &expected) {
            self.err(
                parent_line,
                format!(
                    "'{child_class}' is not assignable to the default property, '{default}', of type '{expected}'.",
                ),
            );
        }
    }

    /// Resolve a default/named child tag to its class for assignability.
    fn model_child_class(&self, tag: &Tag) -> Option<String> {
        // Object/Array literals and unresolvable tags keep their existing
        // path without validation.
        let class = super::manifest::resolve_tag_class(tag, None)?;
        if class == "Object" || class == "Array" {
            return None;
        }
        self.model.class_exists(&class).then_some(class)
    }

    /// Whether `child` is assignable to `expected`: identity, `*`,
    /// `Object`, or a chain ancestor.
    fn assignable(&self, child: &str, expected: &str) -> bool {
        if expected == "*" || expected == "Object" || child == expected {
            return true;
        }
        let Some(info) = self.model.component_info(child) else {
            return true;
        };
        info.ancestors.contains(expected)
    }
}

/// `true` for the state-companion attributes the reference validates
/// outside the type table (`itemCreationPolicy and itemDestructionPolicy
/// attributes must accompany either the includeIn or excludeFrom
/// attribute` — verified by direct reference runs; the accompaniment rule
/// itself belongs to the states phase).
fn is_state_companion(name: &str) -> bool {
    matches!(name, "itemCreationPolicy" | "itemDestructionPolicy")
}

/// `true` for well-formed percent literals (`50%`, `-12.5%`).
fn valid_percent(value: &str) -> bool {
    let body = value.strip_suffix('%').unwrap_or(value);
    if body.is_empty() || value.chars().filter(|c| *c == '%').count() != 1 {
        return false;
    }
    let digits = body.strip_prefix('-').unwrap_or(body);
    if digits.is_empty() {
        return false;
    }
    let mut dot = 0;
    for c in digits.chars() {
        if c == '.' {
            dot += 1;
        } else if !c.is_ascii_digit() {
            return false;
        }
    }
    dot <= 1 && digits != "."
}

impl super::Codegen<'_> {
    /// Reference builder validation for one component element: attribute,
    /// named and default-content initializers checked against the
    /// component model. Emission is untouched; violations accumulate in
    /// `validation_errors` (the compile fails on them later).
    pub(crate) fn validate_element(
        &mut self,
        class: &str,
        line: u32,
        attributes: &[Attribute],
        children: &[Node],
    ) {
        let Some(model) = self.opts.component_model.clone() else {
            return;
        };
        let Some(mut checks) =
            super::validate::ElementValidator::new(model.as_ref(), class, line, &self.prefix_ns)
        else {
            return;
        };
        for attr in attributes {
            checks.attribute(attr);
        }
        let mut defaults: Vec<&Node> = Vec::new();
        for child in children {
            match child {
                Node::Component { tag, children, .. } if Self::is_named_property(child) => {
                    checks.named_child(tag, children);
                }
                Node::Text(_) | Node::State { .. } => {}
                _ => defaults.push(child),
            }
        }
        checks.default_content(line, &defaults);
        self.validation_errors.extend(checks.errors);
    }
}
