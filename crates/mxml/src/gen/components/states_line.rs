//! State object/AddItems rendering split from `components` for the layout cap.

use super::super::scope::StateSpecific;

impl super::super::Codegen<'_> {
    /// One `AddItems` override object. Field order follows
    /// `AddItemsOverride.generateDefinitionBody`
    /// (StatesModel.java:1470-1569): destructionPolicy, itemsFactory,
    /// isStyle, destination, propertyName, position, relativeTo.
    pub(super) fn add_items_init(spec: &StateSpecific) -> super::super::Frag {
        use super::super::render::quoted;
        let mut fields: Vec<super::super::Frag> = Vec::new();
        if spec.transient {
            fields.push("destructionPolicy: \"auto\"".to_string());
        }
        let factory_name = format!("{}_factory", spec.symbol);
        fields.push(format!("itemsFactory: {factory_name}"));
        if spec.is_style {
            fields.push("isStyle: true".to_string());
        }
        match &spec.destination {
            Some(d) => fields.push(format!("destination: {}", quoted(d))),
            None => fields.push("destination: null".to_string()),
        }
        if let Some(property) = &spec.property_name {
            fields.push(format!("propertyName: {}", quoted(property)));
        }
        fields.push(format!("position: {}", quoted(&spec.position)));
        if spec.position == "after" && !spec.relative_to.is_empty() {
            let siblings: Vec<super::super::Frag> =
                spec.relative_to.iter().map(|id| quoted(id)).collect();
            fields.push(format!(
                "relativeTo: {}",
                super::super::render::array_tokens(&siblings)
            ));
        }
        let joined = fields.join(", ");
        format!("new mx.states.AddItems().initializeFromObject({{{joined}}})")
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
    ) -> super::super::Frag {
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
        let mut parts: Vec<super::super::Frag> = Vec::new();
        if let Some(props) = self.state_props.get(name) {
            for (prop, value) in props {
                parts.push(format!("{prop}: {value}"));
            }
        }
        let groups = self.groups_for_state(name);
        if !groups.is_empty() {
            let list = groups
                .iter()
                .map(|g| format!("\"{g}\""))
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("stateGroups: [{list}]"));
        }
        let mut tokens = format!("new State({{name: {}", super::super::render::quoted(name));
        if !parts.is_empty() {
            tokens.push_str(", ");
            tokens.push_str(&parts.join(", "));
        }
        tokens.push_str(", overrides: [");
        tokens.push_str(&overrides.join(", "));
        tokens.push_str("]})");
        tokens
    }
}
