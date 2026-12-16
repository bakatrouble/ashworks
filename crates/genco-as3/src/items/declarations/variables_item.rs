//! `VariablesItem` language item.

use super::bindings_item::Binding;
use crate::items::ItemFormat;
use crate::{FormatOptions, OwnedBinding, Tokens};
use genco::fmt;

/// Structured `variables` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariablesItem {
    pub modifiers: String,
    pub constant: bool,
    pub declarations: Vec<OwnedBinding>,
}

impl ItemFormat for VariablesItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let modifiers = this.modifiers.as_str();
            let constant = this.constant;
            let declarations = this
                .declarations
                .iter()
                .map(|b| Binding {
                    name: &b.name,
                    ty: b.ty.as_deref(),
                    value: b.value.as_ref(),
                })
                .collect::<Vec<_>>();
            let declarations = declarations.as_slice();
            let mut result = crate::BindingsItem::tokens(modifiers, constant, declarations);
            result.append(config.semicolon());
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl VariablesItem {
    /// Construct a terminated variable or constant declaration.
    #[must_use]
    pub fn new(modifiers: &str, constant: bool, declarations: &[Binding<'_>]) -> Self {
        VariablesItem {
            modifiers: modifiers.to_owned(),
            constant,
            declarations: declarations
                .iter()
                .map(|b| OwnedBinding {
                    name: b.name.to_owned(),
                    ty: b.ty.map(str::to_owned),
                    value: b.value.cloned(),
                })
                .collect(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(modifiers: &str, constant: bool, declarations: &[Binding<'_>]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, constant, declarations));
        result
    }
}
