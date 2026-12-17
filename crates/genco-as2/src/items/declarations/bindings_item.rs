//! `BindingsItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `bindings` declaration language item. AS2 adaptation of the
/// `genco-as3` item: there is no `const`, so no constant flag is carried.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingsItem {
    pub modifiers: String,
    pub bindings: Vec<OwnedBinding>,
}

impl ItemFormat for BindingsItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let modifiers = this.modifiers.as_str();
            let bindings = this
                .bindings
                .iter()
                .map(|b| Binding {
                    name: &b.name,
                    ty: b.ty.as_deref(),
                    value: b.value.as_ref(),
                })
                .collect::<Vec<_>>();
            let bindings = bindings.as_slice();
            let mut result = Tokens::new();
            if !modifiers.is_empty() {
                result.append(modifiers.to_owned());
                result.append(" ");
            }
            result.append("var ");
            for (index, binding) in bindings.iter().enumerate() {
                if index != 0 {
                    result.append(config.comma());
                }
                result.append(binding.name.to_owned());
                if let Some(ty) = binding.ty {
                    result.append(config.type_colon());
                    result.append(ty.to_owned());
                }
                if let Some(value) = binding.value {
                    result.append(" = ");
                    result.append(value);
                }
            }
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// One binding in a variable declaration.
pub struct Binding<'a> {
    /// Trusted AS2 identifier.
    pub name: &'a str,
    /// Trusted AS2 type expression, if present.
    pub ty: Option<&'a str>,
    /// Optional initializer expression.
    pub value: Option<&'a Tokens>,
}

/// Owned binding for structured declaration language items.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OwnedBinding {
    pub name: String,
    pub ty: Option<String>,
    pub value: Option<Tokens>,
}

impl BindingsItem {
    /// Construct a variable declaration, without the terminating semicolon.
    ///
    /// This form can be used as a `for` header. Provide at least one binding;
    /// modifier and binding names are trusted AS2 source.
    #[must_use]
    pub fn new(modifiers: &str, bindings: &[Binding<'_>]) -> Self {
        BindingsItem {
            modifiers: modifiers.to_owned(),
            bindings: bindings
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
    pub fn tokens(modifiers: &str, bindings: &[Binding<'_>]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, bindings));
        result
    }
}
