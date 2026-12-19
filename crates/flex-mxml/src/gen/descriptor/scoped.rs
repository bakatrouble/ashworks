//! Descriptor-path state-specific attributes (`name.state`).
//!
//! Java's model walk is path-independent: `ComponentBuilder`'s
//! scoped-name handler (`ComponentBuilder.java:387-410`) routes
//! `name.state` to the state model for every element, descriptor
//! children included — `Model.setProperty`/`setStyle`/`setEvent`
//! (`Model.java:328,489,616`) register on the state, and
//! `StatesModel.generatePropertyOverrides` (`StatesModel.java:767`)
//! emits `SetPropertyOverride`/`SetStyleOverride` per expanded
//! state, redirecting bound values through a declared override
//! instance (`postProcessBindingInstance`, `StatesModel.java:880-920`).
//! The descriptor walk therefore registers scoped attributes through
//! the same `collect_state_overrides` machinery as the factory path
//! (`fn_body`) and skips them in its own binding/property handling,
//! so a scoped binding is never emitted as a `{name}.text.hover`
//! destination binding.

use genco::quote;

use crate::dom::Attribute;

use super::super::Codegen;
use super::super::builder_dispatch::{ScopedCheck, check_scoped_name, is_two_way_primary};
use super::super::manifest::EVENT_ATTRS;
use super::super::model::{ComponentInfo, ValidationError};
use super::super::names::is_style_attr;
use super::super::values::{
    analyze_scoped_name, compose_binding_source, extract_binding_sources, is_binding_value,
};
use super::super::{EventMethod, PendingBinding, TwoWayDest};

impl Codegen<'_> {
    /// Scoped-attribute validation for one descriptor element, the
    /// scoped arms of the factory path's `validate_element`
    /// (`ComponentBuilder.java:389-410`): an undeclared state (or a
    /// language-attribute base) is an error, and a two-way value on a
    /// style base is rejected (`AbstractBuilder.java:648-655`).
    /// MXML 2006 documents are reported by the parent content walk
    /// instead (`build_descriptor_children`), so they stay silent here.
    pub(super) fn validate_descriptor_scoped_attrs(
        &mut self,
        attributes: &[Attribute],
        info: Option<&ComponentInfo>,
        line: u32,
    ) {
        if self.is_2006 {
            return;
        }
        for attr in attributes {
            let Some((base, _state)) = analyze_scoped_name(&attr.name) else {
                continue;
            };
            if !self.is_state_specific_attr(&attr.name) {
                if let ScopedCheck::Error(error) = check_scoped_name(
                    &attr.name,
                    line,
                    self.is_2006,
                    &self.state_names,
                    &self.state_groups,
                ) {
                    self.validation_errors.push(error);
                }
                continue;
            }
            if is_style_attr(base, info) && is_two_way_primary(&attr.value) {
                self.validation_errors.push(ValidationError {
                    line,
                    message: format!(
                        "Initializer for '{base}': two-way data binding expression not allowed here."
                    ),
                });
            }
        }
    }

    /// Binding registration for one descriptor element: scoped
    /// attributes first through `collect_state_overrides` (one-way
    /// clones onto the override declaration's `value`,
    /// `StatesModel.java:880-920`), then the remaining binding
    /// attributes onto this element's member, in attribute order.
    #[allow(
        clippy::too_many_arguments,
        reason = "threads the descriptor member/bindings context (target, attrs, class view, event sink, element line) like collect_state_overrides"
    )]
    pub(super) fn register_descriptor_bindings(
        &mut self,
        name: &str,
        attributes: &[Attribute],
        info: Option<&ComponentInfo>,
        methods: &mut Vec<EventMethod>,
        line: u32,
    ) {
        self.collect_state_overrides(Some(name), attributes, info, methods, line);
        for attr in attributes {
            // State-specific attributes are registered above as
            // overrides; they never become bindings on this element.
            if self.is_state_specific_attr(&attr.name) {
                continue;
            }
            // Events resolve before the binding check
            // (`DeclarationHandler.java:81-89`; event text skips
            // binding detection, `AbstractBuilder.java:616-621`),
            // so handler bodies containing `{…}` never become
            // binding sources here.
            if is_binding_value(&attr.value) && !EVENT_ATTRS.contains(&attr.name.as_str()) {
                if let Some(source) = compose_binding_source(&attr.value) {
                    let attr_name = &attr.name;
                    self.bindings.push(PendingBinding {
                        source,
                        dest: quote!($name.$attr_name),
                        explicit_setter: false,
                        two_way: TwoWayDest::None,
                        line,
                    });
                } else {
                    for (source, tw) in extract_binding_sources(&attr.value) {
                        let attr_name = &attr.name;
                        self.bindings.push(PendingBinding {
                            source,
                            dest: quote!($name.$attr_name),
                            explicit_setter: false,
                            two_way: if tw {
                                TwoWayDest::AttrPath
                            } else {
                                TwoWayDest::None
                            },
                            line,
                        });
                    }
                }
            }
        }
    }
}
