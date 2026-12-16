//! `VariableItem` language item.

use crate::items::ItemFormat;
use crate::items::declarations::bindings_item::Binding;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `variable` language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariableItem {
    pub modifiers: String,
    pub constant: bool,
    pub name: String,
    pub ty: Option<String>,
    pub initializer: Option<Tokens>,
}

impl ItemFormat for VariableItem {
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
            let name = this.name.as_str();
            let ty = this.ty.as_deref();
            let initializer = this.initializer.as_ref();
            crate::VariablesItem::tokens(
                modifiers,
                constant,
                &[Binding {
                    name,
                    ty,
                    value: initializer,
                }],
            )
        };
        tokens.format(out, config, format)
    }
}

impl VariableItem {
    /// Construct a variable or constant declaration.
    ///
    /// Names, modifiers and types are trusted AS3 source. The initializer, when
    /// present, is a token stream so callers can use [`genco::tokens::quoted`].
    #[must_use]
    pub fn new(
        modifiers: &str,
        constant: bool,
        name: &str,
        ty: Option<&str>,
        initializer: Option<&Tokens>,
    ) -> Self {
        VariableItem {
            modifiers: modifiers.to_owned(),
            constant,
            name: name.to_owned(),
            ty: ty.map(str::to_owned),
            initializer: initializer.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        modifiers: &str,
        constant: bool,
        name: &str,
        ty: Option<&str>,
        initializer: Option<&Tokens>,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, constant, name, ty, initializer));
        result
    }
}
