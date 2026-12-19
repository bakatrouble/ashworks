//! State object/AddItems rendering split from `components` for the layout cap.

use super::super::scope::StateSpecific;

impl super::super::Codegen<'_> {
    /// One `AddItems` override object. Field order follows
    /// `AddItemsOverride.generateDefinitionBody`
    /// (StatesModel.java:1470-1569): destructionPolicy, itemsFactory,
    /// isStyle, destination, propertyName, position, relativeTo.
    pub(super) fn add_items_init(spec: &StateSpecific) -> String {
        let mut fields = Vec::new();
        if spec.transient {
            fields.push("destructionPolicy: \"auto\"".to_string());
        }
        fields.push(format!("itemsFactory: {}_factory", spec.symbol));
        if spec.is_style {
            fields.push("isStyle: true".to_string());
        }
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
        format!(
            "new mx.states.AddItems().initializeFromObject({{{}}})",
            fields.join(", ")
        )
    }

    /// One `new State({…})` entry (`genStates`,
    /// StatesGenerator.java:287-308; `State.generateDefinitionBody`,
    /// StatesModel.java:1180-1259): name, other property initializers,
    /// stateGroups, then overrides (AddItems first, StatesModel.java:
    /// 1108-1113). Declared bound overrides queue into `binding_decls`.
    pub(super) fn state_object_line(
        &self,
        name: &str,
        binding_decls: &mut Vec<String>,
    ) -> genco_as3::Tokens {
        let mut overrides = Vec::new();
        for spec in self.state_specifics.iter().rev() {
            if !spec
                .targets(&self.state_names, &self.state_groups)
                .iter()
                .any(|s| s == name)
            {
                continue;
            }
            overrides.push(Self::add_items_init(spec));
        }
        // `State.addOverride` (StatesModel.java:791,812,875): the
        // state-specific property/style/event overrides registered by
        // `generatePropertyOverrides` and
        // `registerStateSpecificEventHandler` join the state's list.
        for override_ in &self.state_overrides {
            if override_.state() == name {
                if let Some(decl) = override_.declaration() {
                    binding_decls.push(decl.to_string());
                }
                overrides.push(override_.as_init());
            }
        }
        // Other property initializers (e.g. `basedOn`) precede the
        // `stateGroups` field (StatesModel.java:1194-1227); the
        // `overrides` array is always written, empty included.
        let mut parts: Vec<genco_as3::Tokens> = Vec::new();
        if let Some(props) = self.state_props.get(name) {
            for (prop, value) in props {
                parts.push(genco::quote!($prop: $value));
            }
        }
        let groups = self.groups_for_state(name);
        if !groups.is_empty() {
            let list = groups
                .iter()
                .map(|g| format!("\"{g}\""))
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(super::super::genco_render::raw(&format!(
                "stateGroups: [{list}]"
            )));
        }
        let mut tokens = super::super::genco_render::raw("new State({name: ");
        tokens.append(super::super::genco_render::quoted(name));
        if !parts.is_empty() {
            tokens.append(", ");
            tokens.append(super::super::genco_render::join_tokens(&parts, ", "));
        }
        tokens.append(", overrides: [");
        tokens.append(super::super::genco_render::join_tokens(
            &overrides
                .iter()
                .map(|o| super::super::genco_render::raw(o))
                .collect::<Vec<_>>(),
            ", ",
        ));
        tokens.append("]})");
        tokens
    }
}
