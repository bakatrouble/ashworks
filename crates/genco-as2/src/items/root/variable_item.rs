//! `VariableItem` language item.

use crate::items::ItemFormat;
use crate::items::declarations::bindings_item::Binding;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A single `var` declaration. AS2 adaptation of the `genco-as3` item:
/// there is no `const`, so no constant flag is carried.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VariableItem {
    pub modifiers: String,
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
            let name = this.name.as_str();
            let ty = this.ty.as_deref();
            let initializer = this.initializer.as_ref();
            crate::VariablesItem::tokens(
                modifiers,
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
    /// Construct a variable declaration.
    ///
    /// Names, modifiers and types are trusted AS2 source. The initializer,
    /// when present, is a token stream so callers can use
    /// [`genco::tokens::quoted`].
    #[must_use]
    pub fn new(
        modifiers: &str,
        name: &str,
        ty: Option<&str>,
        initializer: Option<&Tokens>,
    ) -> Self {
        VariableItem {
            modifiers: modifiers.to_owned(),
            name: name.to_owned(),
            ty: ty.map(str::to_owned),
            initializer: initializer.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        modifiers: &str,
        name: &str,
        ty: Option<&str>,
        initializer: Option<&Tokens>,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, name, ty, initializer));
        result
    }
}
