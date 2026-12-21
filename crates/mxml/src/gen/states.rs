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
//!   register the initializer with the state, not the base instance.
//! * `StatesModel.generatePropertyOverrides` (StatesModel.java:767) emits
//!   `SetPropertyOverride` or `SetStyleOverride` per expanded state
//!   (`expandState`, StatesModel.java:591-606), redirecting bound values
//!   through a declared override instance (`postProcessBindingInstance`,
//!   StatesModel.java:880-920); `registerStateSpecificEventHandler`
//!   (StatesModel.java:808) emits `SetEventOverride`. Override classes:
//!   `StandardDefs.java:272-274`.

use crate::dom::Attribute;

use super::manifest::{EVENT_ATTRS, analyze_scoped_name, is_state_filter};
use super::model::ComponentInfo;
use super::names::{event_import, event_type, is_style_attr};
use super::values::{
    compose_binding_source, extract_binding_sources, is_binding_value, prop_assignment,
};
use super::{Codegen, EventMethod, PendingBinding, TwoWayDest};

pub(crate) use super::states_override::StateOverride;

/// Flags shared by every emitted `StateOverride::Value`.
#[derive(Clone, Copy)]
struct StateValueFlags {
    style: bool,
    base_bound: bool,
    clear: bool,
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
    pub(crate) fn collect_root_state_overrides(
        &mut self,
        attributes: &[Attribute],
        root_line: u32,
    ) {
        let root = self.root_class.clone();
        let info = self.component_info_for(&root);
        let mut methods = Vec::new();
        self.collect_state_overrides(None, attributes, info.as_ref(), &mut methods, root_line);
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
        line: u32,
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
                        line,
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
                let flags = StateValueFlags {
                    style,
                    base_bound,
                    clear,
                };
                if let Some(prop) = self.embed_state_expr(base, &attr.value, info) {
                    self.push_state_values(
                        target,
                        &expanded,
                        base,
                        &super::genco_render::raw(&prop),
                        flags,
                    );
                    continue;
                }
                if is_binding_value(&attr.value) && !clear {
                    self.register_bound_value(
                        base,
                        &attr.value,
                        style,
                        target,
                        base_bound,
                        &expanded,
                        line,
                    );
                } else {
                    let (name, value) = prop_assignment(base, &attr.value, info, self.is_fxg);
                    self.push_state_values(
                        target,
                        &expanded,
                        &name,
                        &super::genco_render::raw(&value),
                        flags,
                    );
                }
            }
        }
    }

    /// Push one `SetPropertyOverride`/`SetStyleOverride` pair per
    /// expanded state.
    fn push_state_values(
        &mut self,
        target: Option<&str>,
        expanded: &[String],
        base: &str,
        value: &genco_lang_as3::Tokens,
        flags: StateValueFlags,
    ) {
        for st in expanded {
            self.state_overrides.push(StateOverride::Value {
                state: st.clone(),
                target: target.map(str::to_string),
                name: base.to_string(),
                value: value.clone(),
                style: flags.style,
                base_bound: flags.base_bound,
                clear: flags.clear,
                declaration: None,
            });
        }
    }

    /// Push one `SetProperty` override per expanded state for a
    /// state-qualified named-property *element* value
    /// (`<s:stroke.state>`, Java `StatesModel` property overrides):
    /// the value already lowered (supporting-function call or
    /// literal), targeting the owner component's symbol.
    pub(crate) fn push_scoped_named_value(
        &mut self,
        target: Option<&str>,
        state: &str,
        prop: &str,
        value: &str,
    ) {
        self.import("mx.states.SetProperty");
        let flags = StateValueFlags {
            style: false,
            base_bound: false,
            clear: false,
        };
        let expanded = self.expand_state(state);
        self.push_state_values(
            target,
            &expanded,
            prop,
            &super::genco_render::raw(value),
            flags,
        );
    }

    /// `@Embed(...)` carrier expression for a state-qualified value,
    /// resolving the base property/style type for `Class` vs `String`.
    fn embed_state_expr(
        &mut self,
        base: &str,
        value: &str,
        info: Option<&ComponentInfo>,
    ) -> Option<String> {
        if !value.trim().starts_with("@Embed(") {
            return None;
        }
        let ty = super::values::resolved_value_type(base, info);
        self.attr_embed_expr(value, ty.as_deref())
    }

    /// `___Class_TagN_event` for the document root (the same shape
    /// `root_attr` names base root handlers).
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
    ///
    /// The clone is one-way even for `@{…}` sources: Java builds it
    /// as a fresh `BindingExpression(source, xmlLineNumber, document)`
    /// (`StatesModel.java:894-897`), whose constructor sets only the
    /// source expression and line (`BindingExpression.java:97-104`) —
    /// no two-way counterpart is copied, and the original expression
    /// is discarded (`StatesModel.java:906-907`). The clone therefore
    /// carries the element's line (`ibid.:896`) for compile-error
    /// mapping, but never generates a reverse store to the source.
    #[expect(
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
        line: u32,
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
            // fail (`declare` only errors for explicit ids). The
            // override model is created with a null parent
            // (`new Model(document, type, null, 0)`,
            // StatesModel.java:886), so it carries no repeater
            // parents even when the scoped element sits inside a
            // repeater: clear the stack for the declaration snapshot
            // (`Model.getRepeaterParents`, Model.java:289-307).
            let saved_parents = std::mem::take(&mut self.repeater_stack);
            let declared = self.declare(&decl, ty, true, false, 0);
            self.repeater_stack = saved_parents;
            let _ = declared;
            self.ensure_auto_bindable(&decl);
            let decl_ref = &decl;
            let dest = genco::quote!($decl_ref.value);
            if let Some(source) = compose_binding_source(raw) {
                self.bindings.push(PendingBinding {
                    source: super::genco_render::raw(&source),
                    dest,
                    explicit_setter: false,
                    two_way: TwoWayDest::None,
                    line,
                });
            } else {
                for (source, _) in extract_binding_sources(raw) {
                    self.bindings.push(PendingBinding {
                        source: super::genco_render::raw(&source),
                        dest: dest.clone(),
                        explicit_setter: false,
                        // One-way clone (see the fn doc): a `@{…}`
                        // source loses its two-way reverse here,
                        // exactly like the Java clone.
                        two_way: TwoWayDest::None,
                        line,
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
                value: super::genco_render::raw("undefined"),
                style,
                base_bound,
                clear: false,
                declaration: Some(decl),
            });
        }
    }
}
