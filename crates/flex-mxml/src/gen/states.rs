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
//!   `SetPropertyOverride` or `SetStyleOverride` per expanded state
//!   (`expandState`, StatesModel.java:591-606), redirecting bound values
//!   through a declared override instance
//!   (`postProcessBindingInstance`, StatesModel.java:880-920);
//!   `registerStateSpecificEventHandler` (StatesModel.java:808) emits
//!   `SetEventOverride`. The override classes are named by
//!   `StandardDefs.CLASS_SETPROPERTY`, `CLASS_SETSTYLE` and
//!   `CLASS_SETEVENTHANDLER` (StandardDefs.java:272-274).

use crate::dom::Attribute;

use super::manifest::{EVENT_ATTRS, analyze_scoped_name, is_state_filter};
use super::model::ComponentInfo;
use super::names::{event_import, event_type, is_style_attr};
use super::values::{
    compose_binding_source, extract_binding_sources, is_binding_value, prop_assignment,
};
use super::{Codegen, EventMethod, PendingBinding, TwoWayDest};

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
        /// `None` for the document root: the `target` field is omitted
        /// (`StatesModel.java:1674-1677,1717-1724`).
        target: Option<String>,
        name: String,
        value: String,
        style: bool,
        /// Base property/style carries a binding (`Model.java:392-399`).
        base_bound: bool,
        /// `@Clear()` value: no `value` field (StatesModel.java:1650).
        clear: bool,
        /// Declared override instance when the value is data-bound
        /// (`postProcessBindingInstance`, StatesModel.java:903).
        declaration: Option<String>,
    },
    /// `SetEventOverride` (`registerStateSpecificEventHandler`,
    /// StatesModel.java:808).
    Event {
        state: String,
        target: Option<String>,
        name: String,
        original_handler: Option<String>,
        handler: String,
        base_bound: bool,
        clear: bool,
    },
}

impl Codegen<'_> {
    /// Whether an attribute is a state-specific initializer (Java
    /// `ComponentBuilder.java:389-410`): a scoped `name.state` on an
    /// MXML 2009+ document whose state (or state group,
    /// `StatesModel.validateState`, StatesModel.java:120-125) is declared.
    pub(crate) fn is_state_specific_attr(&self, name: &str) -> bool {
        let Some((base, state)) = analyze_scoped_name(name) else {
            return false;
        };
        !self.is_2006
            && !is_state_filter(base)
            && (self.state_names.iter().any(|s| s == state)
                || self.state_groups.iter().any(|(g, _)| g == state))
    }

    /// Expand one scoped state through the group map
    /// (`expandState`, StatesModel.java:591-606).
    pub(crate) fn expand_state(&self, state: &str) -> Vec<String> {
        match self.state_groups.iter().find(|(g, _)| g == state) {
            Some((_, members)) => members.clone(),
            None => vec![state.to_string()],
        }
    }

    /// Groups a state belongs to (`getGroupsForState`,
    /// StatesModel.java:977-992), in first-appearance order.
    pub(crate) fn groups_for_state(&self, name: &str) -> Vec<String> {
        self.state_groups
            .iter()
            .filter(|(_, members)| members.iter().any(|m| m == name))
            .map(|(g, _)| g.clone())
            .collect()
    }

    /// Register the root element's scoped attributes (`None` target:
    /// the document root model, `StatesModel.java:1674-1677`). Runs
    /// beside the per-attribute root walk, which skips scoped names.
    pub(crate) fn collect_root_state_overrides(&mut self, attributes: &[Attribute]) {
        let root = self.root_class.clone();
        let info = self.component_info_for(&root);
        let mut methods = Vec::new();
        self.collect_state_overrides(None, attributes, info.as_ref(), &mut methods);
        self.pending_methods.extend(methods);
    }

    /// Register every state-qualified attribute of one component. The
    /// returned event methods follow the base handler in the support
    /// stream, exactly where `fn_body` emits base event handlers.
    pub(crate) fn collect_state_overrides(
        &mut self,
        target: Option<&str>,
        attributes: &[Attribute],
        info: Option<&ComponentInfo>,
        methods: &mut Vec<EventMethod>,
    ) {
        for attr in attributes {
            let Some((base, state)) = analyze_scoped_name(&attr.name) else {
                continue;
            };
            // Java gates scoped attributes on version >= 4 and a declared
            // state or group (ComponentBuilder.java:389-394;
            // StatesModel.java:120-125); MXML 2006 uses the explicit
            // `<mx:State>` override elements instead.
            if !self.is_state_specific_attr(&attr.name) {
                continue;
            }
            let expanded = self.expand_state(state);
            let base_attr = attributes.iter().find(|a| a.name == base);
            // `hasDataBoundProperty`/`hasDataBoundStyle`/
            // `hasDataBoundEvent` (Model.java:392-418): the base
            // (non-state-specific) initializer is a binding.
            let base_bound = base_attr.is_some_and(|a| is_binding_value(&a.value));
            // `@Clear()` (AbstractBuilder.java:158-166): the value
            // parses to `AtClear`, setting `clear` on the override
            // (StatesModel.java:1650,1845).
            let clear = attr.value.trim() == "@Clear()";
            if EVENT_ATTRS.contains(&base) {
                if attr.value.trim().is_empty() {
                    continue;
                }
                let original_handler = match base_attr {
                    Some(a) if !is_binding_value(&a.value) => Some(match target {
                        Some(t) => format!("__{t}_{base}"),
                        None => self.root_event_name(base),
                    }),
                    _ => None,
                };
                let handler = match target {
                    Some(t) => format!("__{t}_{base}_{state}"),
                    None => format!("{}_{state}", self.root_event_name(base)),
                };
                let ty = event_type(base, info);
                self.import(&event_import(base, info));
                self.import("mx.states.SetEventHandler");
                if !clear {
                    methods.push(EventMethod {
                        name: handler.clone(),
                        event_ty: ty,
                        body: attr.value.trim().to_string(),
                    });
                }
                for st in &expanded {
                    self.state_overrides.push(StateOverride::Event {
                        state: st.clone(),
                        target: target.map(str::to_string),
                        name: base.to_string(),
                        original_handler: original_handler.clone(),
                        handler: handler.clone(),
                        base_bound,
                        clear,
                    });
                }
            } else {
                let style = is_style_attr(base, info);
                self.import(if style {
                    "mx.states.SetStyle"
                } else {
                    "mx.states.SetProperty"
                });
                if is_binding_value(&attr.value) && !clear {
                    self.register_bound_value(
                        base,
                        &attr.value,
                        style,
                        target,
                        base_bound,
                        &expanded,
                    );
                } else {
                    let (name, value) = prop_assignment(base, &attr.value, info, self.is_fxg);
                    for st in &expanded {
                        self.state_overrides.push(StateOverride::Value {
                            state: st.clone(),
                            target: target.map(str::to_string),
                            name: name.clone(),
                            value: value.clone(),
                            style,
                            base_bound,
                            clear,
                            declaration: None,
                        });
                    }
                }
            }
        }
    }

    /// `___Class_TagN_event` for the document root (the same shape
    /// `root_attr` names base root handlers with).
    fn root_event_name(&self, event: &str) -> String {
        format!(
            "___{}_{}{}_{}",
            self.opts.class_name, self.root_short, self.root_tag_n, event
        )
    }

    /// `postProcessBindingInstance` (StatesModel.java:880-920): each
    /// expanded state's override gets its own declared instance
    /// (`ensureDeclaration`, ibid.:885-887) targeted by a clone of the
    /// binding on its `value` property (ibid.:893-903). Autogenerated
    /// declaration ids follow `MxmlDocument.ensureId`
    /// (MxmlDocument.java:807-822): `_{Class}_{ShortType}{n}`.
    #[allow(
        clippy::too_many_arguments,
        reason = "threads the SetPropertyOverride constructor context (StatesModel.java:1644-1652)"
    )]
    fn register_bound_value(
        &mut self,
        base: &str,
        raw: &str,
        style: bool,
        target: Option<&str>,
        base_bound: bool,
        expanded: &[String],
    ) {
        let (short, ty) = if style {
            ("SetStyle", "mx.states.SetStyle")
        } else {
            ("SetProperty", "mx.states.SetProperty")
        };
        let prop = prop_assignment(base, raw, None, self.is_fxg).0;
        for st in expanded {
            let n = self.next_num(short);
            let decl = format!("_{}_{short}{n}", self.opts.class_name);
            // Autogenerated declarations skip validation and cannot
            // fail (`declare` only errors for explicit ids).
            let _ = self.declare(&decl, ty, true, false, 0);
            self.ensure_auto_bindable(&decl);
            let dest = format!("{decl}.value");
            if let Some(source) = compose_binding_source(raw) {
                self.bindings.push(PendingBinding {
                    source,
                    dest,
                    explicit_setter: false,
                    two_way: TwoWayDest::None,
                });
            } else {
                for (source, tw) in extract_binding_sources(raw) {
                    self.bindings.push(PendingBinding {
                        source,
                        dest: dest.clone(),
                        explicit_setter: false,
                        two_way: if tw {
                            TwoWayDest::AttrPath
                        } else {
                            TwoWayDest::None
                        },
                    });
                }
            }
            self.state_overrides.push(StateOverride::Value {
                state: st.clone(),
                target: target.map(str::to_string),
                name: prop.clone(),
                // A bound value renders as `undefined`; the binding
                // drives the declared instance instead
                // (StatesModel.java:1750-1755).
                value: "undefined".to_string(),
                style,
                base_bound,
                clear: false,
                declaration: Some(decl),
            });
        }
    }
}

impl StateOverride {
    /// Render the `new mx.states.X().initializeFromObject({...})` shape
    /// emitted by `Override.getDefinitionBody` (StatesModel.java:1654-1682,
    /// 1850-1888). Bound values wrap in the declaration cast
    /// (StatesModel.java:1782-1792).
    pub(crate) fn as_init(&self) -> String {
        match self {
            Self::Value {
                target,
                name,
                value,
                style,
                base_bound,
                clear,
                declaration,
                ..
            } => {
                let class = if *style { "SetStyle" } else { "SetProperty" };
                let mut fields = Vec::new();
                if *base_bound {
                    fields.push("isBaseValueDataBound: true".to_string());
                }
                if let Some(target) = target {
                    fields.push(format!("target: \"{target}\""));
                }
                fields.push(format!("name: \"{name}\""));
                if !clear {
                    fields.push(format!("value: {value}"));
                }
                let init = format!(
                    "new mx.states.{class}().initializeFromObject({{{}}})",
                    fields.join(", ")
                );
                match declaration {
                    Some(decl) => format!("{decl} = mx.states.{class}({init})"),
                    None => init,
                }
            }
            Self::Event {
                target,
                name,
                original_handler,
                handler,
                base_bound,
                clear,
                ..
            } => {
                let mut fields = Vec::new();
                if *base_bound {
                    fields.push("isBaseValueDataBound: true".to_string());
                }
                if let Some(target) = target {
                    fields.push(format!("target: \"{target}\""));
                }
                fields.push(format!("name: \"{name}\""));
                if let Some(base) = original_handler {
                    fields.push(format!("originalHandlerFunction: {base}"));
                }
                if !clear {
                    fields.push(format!("handlerFunction: {handler}"));
                }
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

    /// Declared override instance for bound values, queued after the
    /// states array by `genBindingInitializersAST`
    /// (StatesGenerator.java:197-233).
    pub(crate) fn declaration(&self) -> Option<&str> {
        match self {
            Self::Value { declaration, .. } => declaration.as_deref(),
            Self::Event { .. } => None,
        }
    }
}
