//! State-filtered children: factory closures plus `AddItems` wiring.
//!
//! A visual child carrying `includeIn`/`excludeFrom` (with a `<states>`
//! block present) is built by a supporting function and instantiated in
//! a `DeferredInstanceFromFunction` closure, wired per state via
//! `mx.states.AddItems` (the `StatesGenerator` shape). Children with
//! nested `State` content are rejected: the reference reports
//! `State overrides may no longer be explicitly declared`.

use crate::dom::{Attribute, Node, Tag};

use super::exprs::attr_value;
use super::manifest::{is_state_companion, is_state_filter};
use super::{Codegen, GenError, StateSpecific};

impl Codegen<'_> {
    /// True when a visual child takes the state-filter factory path.
    pub(crate) fn is_state_filtered(
        &self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
    ) -> bool {
        let _ = (tag, children);
        self.states_declared
            && attributes
                .iter()
                .any(|a| is_state_filter(&a.name) && !a.value.trim().is_empty())
    }

    /// Build a state-filtered child: supporting function plus factory
    /// closure, excluded from the normal content/descriptor flow.
    pub(crate) fn emit_filtered(
        &mut self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
    ) -> Result<(), GenError> {
        let plain: Vec<Attribute> = attributes
            .iter()
            .filter(|a| !is_state_filter(&a.name) && !is_state_companion(&a.name))
            .cloned()
            .collect();
        let id = attr_value(&plain, "id");
        let call = self.support_component(tag, &plain, children, id)?;
        let factory = self.fresh_factory();
        self.factory_bodies
            .push((factory.clone(), call, Vec::new()));
        let includes = attr_value(attributes, "includeIn").map_or_default(|v| {
            v.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        });
        let excludes = attr_value(attributes, "excludeFrom").map_or_default(|v| {
            v.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        });
        self.state_specifics.push(StateSpecific {
            factory,
            includes,
            excludes,
        });
        Ok(())
    }

    /// Reject nested `State` content at the root `<states>` element: the
    /// reference (`StatesModel` legacy check) reports
    /// `State overrides may no longer be explicitly declared`
    /// for exactly this shape.
    pub(crate) fn reject_nested_states(children: &[Node]) -> Result<(), GenError> {
        // Legacy override elements the reference still accepts inside a
        // `State` (`AddChild`, `AddItems`, `RemoveChild`, `SetProperty`,
        // `SetStyle`, `SetEventHandler`, `Reparent`, `SetTransient` …):
        // anything else (a visual child like `<s:Button>`) is the
        // explicitly-declared-override error.
        const OVERRIDES: &[&str] = &[
            "AddChild",
            "AddItems",
            "RemoveChild",
            "SetProperty",
            "SetStyle",
            "SetEventHandler",
            "Reparent",
            "SetTransient",
        ];
        for child in children {
            if let Node::Component { tag, children, .. } = child {
                if tag.local != "states" {
                    continue;
                }
                for state in children {
                    if let Node::State { children, line, .. } = state {
                        for item in children {
                            if matches!(item, Node::Text(_)) {
                                continue;
                            }
                            let allowed = match item {
                                Node::Component { tag, .. } | Node::Anonymous { tag, .. } => {
                                    OVERRIDES.contains(&tag.local.as_str())
                                }
                                Node::Reparent { .. } => true,
                                _ => false,
                            };
                            if !allowed {
                                return Err(GenError::InvalidOverrideDeclaration { line: *line });
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// State factories + the `states` array + `currentState`, emitted
    /// after the `// events` section (`getStatesDeclaration`). Mirrors
    /// the reference `S01` shape: `DeferredInstanceFromFunction`
    /// factories plus `AddItems` overrides with
    /// `destination: null, position: "first"`.
    pub(crate) fn finish_states(&mut self) {
        if self.state_names.is_empty() {
            return;
        }
        if self.explicit_states.is_some() {
            // The state factories are constructor properties, emitted
            // with the other root properties by the descriptor path.
            return;
        }
        self.import("mx.states.State");
        self.import("mx.states.AddItems");
        self.import("mx.core.DeferredInstanceFromFunction");
        let mut lines = Vec::new();
        // `StatesModel.java:140-148` initializes `currentState` only for
        // `info.getVersion() >= 4` (MXML 2009+).
        if !self.is_2006 {
            lines.push(format!("this.currentState = \"{}\";", self.state_names[0]));
        }
        for (factory, call, stmts) in std::mem::take(&mut self.factory_bodies) {
            lines.push(format!(
                "var {factory}:mx.core.DeferredInstanceFromFunction = new mx.core.DeferredInstanceFromFunction(function():* {{"
            ));
            for s in stmts {
                lines.push(format!("    {s}"));
            }
            lines.push(format!("    return {call};"));
            lines.push("});".to_string());
        }
        let mut states = Vec::new();
        for name in self.state_names.clone() {
            let mut overrides = Vec::new();
            for spec in &self.state_specifics {
                let targets = if spec.includes.is_empty() {
                    self.state_names
                        .iter()
                        .filter(|s| !spec.excludes.contains(s))
                        .cloned()
                        .collect()
                } else {
                    spec.includes.clone()
                };
                if targets.contains(&name) {
                    overrides.push(format!(
                        "new mx.states.AddItems().initializeFromObject({{itemsFactory: {}, destination: null, position: \"first\"}})",
                        spec.factory
                    ));
                }
            }
            // `State.addOverride` (StatesModel.java:791,812,875): the
            // state-specific property/style/event overrides registered by
            // `generatePropertyOverrides` and
            // `registerStateSpecificEventHandler` join the state's list.
            for override_ in &self.state_overrides {
                if override_.state() == name {
                    overrides.push(override_.as_init());
                }
            }
            // Java `State.generateDefinitionBody` (StatesModel.java:
            // 1194-1211) emits the State model's other property
            // initializers (e.g. `basedOn`) between `name` and
            // `overrides`, then always writes `overrides: [...]` —
            // empty list included — with the imported short `State`
            // name (StatesModel.java:1122-1153).
            let based_on = self
                .state_based_on
                .get(&name)
                .map_or_else(String::new, |b| format!(", basedOn: \"{b}\""));
            states.push(format!(
                "new State({{name: \"{name}\"{based_on}, overrides: [{}]}})",
                overrides.join(", ")
            ));
        }
        // `StatesGenerator.genStates` (`StatesGenerator.java:293`) emits
        // `states = [...]` with no `this.` prefix.
        lines.push(format!("states = [{}];", states.join(", ")));
        self.states_lines = lines;
    }
}
