//! State-specific initializers on component attributes (`name.state`).
//!
//! Java rules (all general, no per-case data):
//!
//! * `TextParser.isScopedName` / `analyzeScopedName` (TextParser.java:1133,
//!   1141) split a scoped attribute into base name and state name.
//! * `ComponentBuilder.ComponentAttributeHandler.invoke`
//!   (ComponentBuilder.java:387-410) validates the state (MXML 2009+),
//!   calls `component.ensureDeclaration()` and dispatches the base name
//!   with its state through `DeclarationHandler.invoke`
//!   (DeclarationHandler.java:81-129).
//! * `Model.setProperty`/`setStyle`/`setEvent` (Model.java:328,489,616)
//!   register the initializer with the state instead of assigning it to
//!   the base instance.
//! * `StatesModel.generatePropertyOverrides` (StatesModel.java:767) emits
//!   `SetPropertyOverride` or `SetStyleOverride`;
//!   `registerStateSpecificEventHandler` (StatesModel.java:808) emits
//!   `SetEventOverride`. The override classes are named by
//!   `StandardDefs.CLASS_SETPROPERTY`, `CLASS_SETSTYLE` and
//!   `CLASS_SETEVENTHANDLER` (StandardDefs.java:272-274).

use crate::dom::Attribute;

use super::manifest::{EVENT_ATTRS, analyze_scoped_name, is_state_filter};
use super::model::ComponentInfo;
use super::names::{event_import, event_type, is_style_attr};
use super::values::prop_assignment;
use super::{Codegen, EventMethod};

/// One state-specific initializer registered on a `State`'s `overrides`
/// list. Java `TextParser.analyzeScopedName` (TextParser.java:1141) splits
/// a `name.state` attribute and `Model.setProperty`/`setStyle`/`setEvent`
/// (Model.java:328,489,616) route it to `StatesModel.registerStateSpecific*`.
#[derive(Debug, Clone)]
pub(crate) enum StateOverride {
    /// `SetPropertyOverride` / `SetStyleOverride` (`isStyle` in
    /// `generatePropertyOverrides`, StatesModel.java:767).
    Value {
        state: String,
        target: String,
        name: String,
        value: String,
        style: bool,
    },
    /// `SetEventOverride` (`registerStateSpecificEventHandler`,
    /// StatesModel.java:808).
    Event {
        state: String,
        target: String,
        name: String,
        original_handler: Option<String>,
        handler: String,
    },
}

impl Codegen<'_> {
    /// Whether an attribute is a state-specific initializer (Java
    /// `ComponentBuilder.java:389-410`): a scoped `name.state` on an
    /// MXML 2009+ document whose state is declared.
    pub(crate) fn is_state_specific_attr(&self, name: &str) -> bool {
        let Some((base, state)) = analyze_scoped_name(name) else {
            return false;
        };
        !self.is_2006 && !is_state_filter(base) && self.state_names.iter().any(|s| s == state)
    }

    /// Register every state-qualified attribute of one component. The
    /// returned event methods follow the base handler in the support
    /// stream, exactly where `fn_body` emits base event handlers.
    pub(crate) fn collect_state_overrides(
        &mut self,
        target: &str,
        attributes: &[Attribute],
        info: Option<&ComponentInfo>,
        methods: &mut Vec<EventMethod>,
    ) {
        for attr in attributes {
            let Some((base, state)) = analyze_scoped_name(&attr.name) else {
                continue;
            };
            // Java gates scoped attributes on version >= 4 and a declared
            // state (ComponentBuilder.java:389-394); MXML 2006 uses the
            // explicit `<mx:State>` override elements instead.
            if !self.is_state_specific_attr(&attr.name) {
                continue;
            }
            if EVENT_ATTRS.contains(&base) {
                if attr.value.trim().is_empty() {
                    continue;
                }
                let original_handler = attributes
                    .iter()
                    .find(|a| a.name == base)
                    .map(|_| format!("__{target}_{base}"));
                let handler = format!("__{target}_{base}_{state}");
                let ty = event_type(base, info);
                self.import(&event_import(base, info));
                self.import("mx.states.SetEventHandler");
                methods.push(EventMethod {
                    name: handler.clone(),
                    event_ty: ty,
                    body: attr.value.trim().to_string(),
                });
                self.state_overrides.push(StateOverride::Event {
                    state: state.to_string(),
                    target: target.to_string(),
                    name: base.to_string(),
                    original_handler,
                    handler,
                });
            } else {
                let style = is_style_attr(base, info);
                let (name, value) = prop_assignment(base, &attr.value, info, self.is_fxg);
                self.import(if style {
                    "mx.states.SetStyle"
                } else {
                    "mx.states.SetProperty"
                });
                self.state_overrides.push(StateOverride::Value {
                    state: state.to_string(),
                    target: target.to_string(),
                    name,
                    value,
                    style,
                });
            }
        }
    }
}

impl StateOverride {
    /// Render the `new mx.states.X().initializeFromObject({...})` shape
    /// emitted by `Override.getDefinitionBody` (StatesModel.java:1654-1682,
    /// 1850-1888).
    pub(crate) fn as_init(&self) -> String {
        match self {
            Self::Value {
                target,
                name,
                value,
                style,
                ..
            } => {
                let class = if *style { "SetStyle" } else { "SetProperty" };
                format!(
                    "new mx.states.{class}().initializeFromObject({{target: \"{target}\", name: \"{name}\", value: {value}}})"
                )
            }
            Self::Event {
                target,
                name,
                original_handler,
                handler,
                ..
            } => {
                let mut fields = vec![format!("target: \"{target}\""), format!("name: \"{name}\"")];
                if let Some(base) = original_handler {
                    fields.push(format!("originalHandlerFunction: {base}"));
                }
                fields.push(format!("handlerFunction: {handler}"));
                format!(
                    "new mx.states.SetEventHandler().initializeFromObject({{{}}})",
                    fields.join(", ")
                )
            }
        }
    }

    /// The state this override is registered on (`state.addOverride`,
    /// StatesModel.java:791,812).
    pub(crate) fn state(&self) -> &str {
        match self {
            Self::Value { state, .. } | Self::Event { state, .. } => state,
        }
    }
}
