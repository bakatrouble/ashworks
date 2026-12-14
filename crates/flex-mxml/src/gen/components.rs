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
use super::{Codegen, ContentSibling, GenError, StateSpecific};

impl Codegen<'_> {
    /// True when a visual child takes the state-filter factory path.
    /// Pre-Flex-4 documents (MXML 2006) never qualify:
    /// `ComponentBuilder.isSpecialAttribute` (ComponentBuilder.java:
    /// 849-877) makes only `id` special below version 4, so
    /// `includeIn`/`excludeFrom` resolve as ordinary component
    /// attributes (and fail there).
    pub(crate) fn is_state_filtered(
        &self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
    ) -> bool {
        let _ = (tag, children);
        !self.is_2006
            && self.states_declared
            && attributes
                .iter()
                .any(|a| is_state_filter(&a.name) && !a.value.trim().is_empty())
    }

    /// Build a state-filtered child: supporting function excluded
    /// from the parent's unconditional content, plus the shared
    /// `AddItems` registration (`registerStateSpecificNode`,
    /// StatesModel.java:178-268). `preceding` is the parent's
    /// default-content siblings built so far, for relative placement.
    #[allow(
        clippy::too_many_arguments,
        reason = "threads the AddItems context (destination/property/preceding siblings) beside the node"
    )]
    pub(crate) fn emit_filtered(
        &mut self,
        tag: &Tag,
        attributes: &[Attribute],
        children: &[Node],
        destination: Option<String>,
        property_name: Option<String>,
        preceding: &[ContentSibling],
    ) -> Result<(), GenError> {
        let plain: Vec<Attribute> = attributes
            .iter()
            .filter(|a| !is_state_filter(&a.name) && !is_state_companion(&a.name))
            .cloned()
            .collect();
        let id = attr_value(&plain, "id");
        let call = self.support_component(tag, &plain, children, id)?;
        let func = call.strip_suffix("()").unwrap_or(&call).to_string();
        let symbol = func
            .strip_suffix("_i")
            .or_else(|| func.strip_suffix("_c"))
            .unwrap_or(&func)
            .to_string();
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
        // `buildRelativeSiblingList` (StatesModel.java:702-742) walks
        // preceding siblings backwards. It runs before this model's
        // states are set (StatesModel.java:209 vs 246), so `hasState`
        // is always false there: state-specific siblings never
        // intersect and are skipped, and the walk stops at the first
        // persistent sibling. Effective Java behavior, verified
        // against reference compiles.
        let mut relative_to = Vec::new();
        for sibling in preceding.iter().rev() {
            if !sibling.state_specific {
                relative_to.push(sibling.id.clone());
                break;
            }
        }
        let position = if relative_to.is_empty() {
            "first".to_string()
        } else {
            "after".to_string()
        };
        self.state_specifics.push(StateSpecific {
            symbol,
            func,
            includes,
            excludes,
            destination,
            property_name,
            position,
            relative_to,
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

    /// Shared factories + the `states` array + `currentState`, emitted
    /// after the `// events` section (`getStatesDeclaration`). Mirrors
    /// `StatesGenerator.getStatesASTInitializers`
    /// (StatesGenerator.java:96-110): shared `DeferredInstanceFromFunction`
    /// variables first, then the states array.
    pub(crate) fn finish_states(&mut self) {
        if self.state_names.is_empty() {
            return;
        }
        if self.explicit_states.is_some() {
            // The state factories are constructor properties, emitted
            // with the other root properties by the descriptor path.
            return;
        }
        if self.is_2006 {
            // Version < 4 documents get no states declaration at all
            // (`MxmlDocument.getStatesDeclaration`,
            // MxmlDocument.java:1023-1027; the AST twin gates
            // identically (ImplementationGenerator.java:1369-1379)).
            // The 2006 explicit-override
            // syntax above is the only states emission.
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
        // `genSharedFactoriesAST` (StatesGenerator.java:138-179):
        // one local per shared object, named `{symbol}_factory`,
        // wrapping the supporting function by reference (no closure).
        // `sharedObjects` is a `TreeMap` (StatesModel.java:102), so
        // emission follows definition-name order.
        let mut shared: Vec<&StateSpecific> = Vec::new();
        for spec in &self.state_specifics {
            if !shared.iter().any(|s| s.symbol == spec.symbol) {
                shared.push(spec);
            }
        }
        shared.sort_by(|a, b| a.symbol.cmp(&b.symbol));
        for spec in shared {
            lines.push(format!(
                "var {}_factory:mx.core.DeferredInstanceFromFunction = \
                 new mx.core.DeferredInstanceFromFunction({});",
                spec.symbol, spec.func
            ));
        }
        let mut states = Vec::new();
        for name in self.state_names.clone() {
            let mut overrides = Vec::new();
            // `State.addOverride` inserts each `AddItems` at index 0
            // (StatesModel.java:1108-1111), so a state's AddItems
            // overrides lead the list in reverse registration order.
            // Field order follows `AddItemsOverride.generateDefinitionBody`
            // (StatesModel.java:1479-1568).
            for spec in self.state_specifics.iter().rev() {
                if !spec.targets(&self.state_names).contains(&name) {
                    continue;
                }
                let mut fields = vec![format!("itemsFactory: {}_factory", spec.symbol)];
                let destination = spec
                    .destination
                    .as_ref()
                    .map_or_else(|| "null".to_string(), |d| format!("\"{d}\""));
                fields.push(format!("destination: {destination}"));
                if let Some(property) = &spec.property_name {
                    fields.push(format!("propertyName: \"{property}\""));
                }
                fields.push(format!("position: \"{}\"", spec.position));
                if spec.position == "after" && !spec.relative_to.is_empty() {
                    let siblings = spec
                        .relative_to
                        .iter()
                        .map(|id| format!("\"{id}\""))
                        .collect::<Vec<_>>()
                        .join(", ");
                    fields.push(format!("relativeTo: [{siblings}]"));
                }
                overrides.push(format!(
                    "new mx.states.AddItems().initializeFromObject({{{}}})",
                    fields.join(", ")
                ));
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
