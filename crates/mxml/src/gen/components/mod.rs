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
use super::{Codegen, ContentSibling, GenError, LayerInfo, StateSpecific};

mod states_line;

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
    #[expect(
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
        is_style: bool,
        chain: &[LayerInfo],
    ) -> Result<(), GenError> {
        // `processStateAttributes` runs on the original node before
        // the filtered child is rebuilt without its filters
        // (AbstractBuilder.java:440-506 via
        // `ComponentBuilder.processSpecialAttributes`).
        if !self.is_2006 {
            self.validation_errors
                .extend(super::builder_state::state_attr_errors(
                    attributes,
                    tag.line,
                    &self.state_names,
                    &self.state_groups,
                    true,
                ));
        }
        let plain: Vec<Attribute> = attributes
            .iter()
            .filter(|a| !is_state_filter(&a.name) && !is_state_companion(&a.name))
            .cloned()
            .collect();
        let id = attr_value(&plain, "id");
        let call = self.support_component(tag, &plain, children, id, true, chain)?;
        let call_text = call.clone();
        let func = call_text
            .strip_suffix("()")
            .unwrap_or(&call_text)
            .to_string();
        let symbol = func
            .strip_suffix("_i")
            .or_else(|| func.strip_suffix("_c"))
            .unwrap_or(&func)
            .to_string();
        // `TextParser.parseStringList` (`AbstractBuilder.java:460-461`
        // feeds `registerStateSpecificNode`): quote/bracket-aware,
        // empty elements survive.
        let includes = attr_value(attributes, "includeIn")
            .map_or_default(|v| super::values::parse_string_list(Some(&v)));
        let excludes = attr_value(attributes, "excludeFrom")
            .map_or_default(|v| super::values::parse_string_list(Some(&v)));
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
        // Companion pseudo-attributes (`processStateAttributes`,
        // AbstractBuilder.java:466-484): `"auto"` destruction marks
        // the model transient, `"immediate"` creation registers
        // early init; both leave `plain` via the companion strip.
        let transient = attr_value(attributes, "itemDestructionPolicy").as_deref() == Some("auto");
        let early_init =
            attr_value(attributes, "itemCreationPolicy").as_deref() == Some("immediate");
        self.state_specifics.push(StateSpecific {
            symbol,
            func,
            includes,
            excludes,
            destination,
            property_name,
            position,
            relative_to,
            transient,
            early_init,
            is_style,
        });
        Ok(())
    }

    /// Reject explicitly declared `State` content
    /// (`ComponentBuilder.analyze(StateNode)`,
    /// `ComponentBuilder.java:162-175`): in version >= 4 documents a
    /// `State` with any child or an `overrides` attribute logs
    /// `InvalidOverrideDeclaration` ("State overrides may no longer
    /// be explicitly declared…", `compiler_en.properties:287`); only
    /// version < 4 documents process explicit override children
    /// (`processChildren`, ibid.:164-167). The walk covers every
    /// `states` property element (Java analyzes `StateNode`s wherever
    /// the property initializer appears), not just root children.
    pub(crate) fn reject_nested_states(&self, nodes: &[Node]) -> Result<(), GenError> {
        // Legacy override elements a version < 4 `State` may still
        // carry (`AddChild`, `AddItems`, `RemoveChild`, `SetProperty`,
        // `SetStyle`, `SetEventHandler`, `Reparent`, `SetTransient` …):
        // anything else (a visual child like `<mx:Button>`) is the
        // explicitly-declared-override error there too.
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
        for node in nodes {
            if let Node::Component { tag, children, .. } = node
                && tag.local == "states"
                && Self::is_named_property(node)
            {
                for state in children {
                    if let Node::State {
                        attributes,
                        children: kids,
                        line,
                    } = state
                    {
                        let explicit = if self.is_2006 {
                            kids.iter().any(|item| {
                                !matches!(item, Node::Text(_))
                                    && !match item {
                                        Node::Component { tag, .. }
                                        | Node::Anonymous { tag, .. } => {
                                            OVERRIDES.contains(&tag.local.as_str())
                                        }
                                        Node::Reparent { .. } => true,
                                        _ => false,
                                    }
                            })
                        } else {
                            !kids.is_empty()
                                || attributes
                                    .iter()
                                    .any(|a| a.name.rsplit(':').next() == Some("overrides"))
                        };
                        if explicit {
                            return Err(GenError::InvalidOverrideDeclaration { line: *line });
                        }
                    }
                }
            }
            self.reject_nested_states(super::builder_dispatch::children_of(node))?;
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
        // `AddItems` is imported only when an `AddItems` override is
        // actually emitted (state-specific deferred children reach
        // `add_items_init` via `state_specifics`): the reference
        // template imports referenced classes only, and an unused
        // import seeds a linker dependency edge that pulls the
        // `mx.states.AddItems` script closure into the SWF.
        if !self.state_specifics.is_empty() {
            self.import("mx.states.AddItems");
        }
        self.import("mx.core.DeferredInstanceFromFunction");
        let mut lines: Vec<super::Frag> = Vec::new();
        // `StatesModel.setInitialState` (StatesModel.java:139-150)
        // initializes `currentState` to the first state only for
        // `info.getVersion() >= 4` (MXML 2009+) and only when the
        // root does not already carry the property — an explicit
        // `currentState` attribute/element is emitted once with the
        // root properties instead.
        if !self.is_2006 && !self.root_has_current_state {
            let first_state = &self.state_names[0];
            lines.push(format!(
                "this.currentState = {};",
                super::render::quoted(first_state)
            ));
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
            let factory_name = format!("{}_factory", spec.symbol);
            let func = &spec.func;
            lines.push(format!(
                "var {factory_name}:mx.core.DeferredInstanceFromFunction = new mx.core.DeferredInstanceFromFunction({func});"
            ));
        }
        let mut states = Vec::new();
        // Declared override instances queued for binding execution,
        // in `genStates` order (StatesGenerator.java:287-308 ->
        // `genBindingInitializersAST`, ibid.:197-233).
        let mut binding_decls: Vec<String> = Vec::new();
        for name in self.state_names.clone() {
            // `State.addOverride` inserts each `AddItems` at index 0
            // (StatesModel.java:1108-1111), so a state's AddItems
            // overrides lead its list in reverse registration order
            // (see `state_object_line`).
            states.push(self.state_object_line(&name, &mut binding_decls));
        }
        // `StatesGenerator.genStates` (`StatesGenerator.java:293`) emits
        // `states = [...]` with no `this.` prefix.
        let mut states_line = String::from("states = [");
        for (i, state) in states.into_iter().enumerate() {
            if i > 0 {
                states_line.push_str(", ");
            }
            states_line.push_str(&state);
        }
        states_line.push_str("];");
        lines.push(states_line);
        // `genBindingInitializersAST` (StatesGenerator.java:197-233)
        // runs next in `getStatesASTInitializers` (ibid.:96-110).
        for decl in binding_decls {
            lines.push(format!(
                "mx.binding.BindingManager.executeBindings(this, {}, {decl});",
                super::render::quoted(&decl)
            ));
        }
        // `genImmediateInitsAST` (StatesGenerator.java:255-281) closes
        // the sequence: `itemCreationPolicy="immediate"` nodes
        // instantiate up front (AbstractBuilder.java:468-474).
        for spec in &self.state_specifics {
            if spec.early_init {
                let factory_name = format!("{}_factory", spec.symbol);
                lines.push(format!("{factory_name}.getInstance();"));
            }
        }
        self.states_lines = lines;
    }
}
