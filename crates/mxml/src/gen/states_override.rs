//! `StateOverride` model + initializer rendering for scoped state overrides.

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
        value: genco_lang_as3::Tokens,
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

impl StateOverride {
    /// Render the `new mx.states.X().initializeFromObject({...})` shape
    /// emitted by `Override.getDefinitionBody` (StatesModel.java:1654-1682,
    /// 1850-1888). Bound values wrap in the declaration cast
    /// (StatesModel.java:1782-1792).
    pub(crate) fn as_init(&self) -> genco_lang_as3::Tokens {
        use super::genco_render::{join_tokens, quoted, raw};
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
                let mut fields: Vec<genco_lang_as3::Tokens> = Vec::new();
                if *base_bound {
                    fields.push(raw("isBaseValueDataBound: true"));
                }
                if let Some(target) = target {
                    fields.push(genco::quote!(target: $(quoted(target))));
                }
                fields.push(genco::quote!(name: $(quoted(name))));
                if !clear {
                    fields.push(genco::quote!(value: $value));
                }
                let init = {
                    let mut tokens =
                        raw(&format!("new mx.states.{class}().initializeFromObject({{"));
                    tokens.append(join_tokens(&fields, ", "));
                    tokens.append("})");
                    tokens
                };
                match declaration {
                    Some(decl) => {
                        let mut tokens = raw(&format!("{decl} = mx.states.{class}("));
                        tokens.append(init);
                        tokens.append(")");
                        tokens
                    }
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
                let mut fields: Vec<genco_lang_as3::Tokens> = Vec::new();
                if *base_bound {
                    fields.push(raw("isBaseValueDataBound: true"));
                }
                if let Some(target) = target {
                    fields.push(genco::quote!(target: $(quoted(target))));
                }
                fields.push(genco::quote!(name: $(quoted(name))));
                if let Some(base) = original_handler {
                    fields.push(genco::quote!(originalHandlerFunction: $base));
                }
                if !clear {
                    fields.push(genco::quote!(handlerFunction: $handler));
                }
                let mut tokens = raw("new mx.states.SetEventHandler().initializeFromObject({");
                tokens.append(join_tokens(&fields, ", "));
                tokens.append("})");
                tokens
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
