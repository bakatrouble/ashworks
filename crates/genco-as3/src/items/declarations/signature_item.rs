//! `SignatureItem` language item.

use super::function_item::{OwnedParameter, Parameter};
use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `signature` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignatureItem {
    pub modifiers: String,
    pub name: String,
    pub parameters: Vec<OwnedParameter>,
    pub return_type: Option<String>,
}

impl ItemFormat for SignatureItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut header = String::new();
        if !self.modifiers.is_empty() {
            header.push_str(&self.modifiers);
            header.push(' ');
        }
        header.push_str("function");
        if !self.name.is_empty() || config.insert_space_anonymous_function_keyword {
            header.push(' ');
        }
        header.push_str(&self.name);
        header.push('(');
        for (index, parameter) in self.parameters.iter().enumerate() {
            if index != 0 {
                header.push_str(config.comma());
            }
            header.push_str(&parameter.name);
            if let Some(ty) = &parameter.ty {
                header.push_str(if config.insert_space_after_type_colon {
                    ": "
                } else {
                    ":"
                });
                header.push_str(ty);
            }
            if let Some(default) = &parameter.default {
                header.push_str(" = ");
                header.push_str(default);
            }
        }
        header.push(')');
        if let Some(ty) = &self.return_type {
            header.push_str(if config.insert_space_after_type_colon {
                ": "
            } else {
                ":"
            });
            header.push_str(ty);
        }
        header.push_str(config.semicolon());
        let mut result = Tokens::new();
        result.append(header);
        crate::Declaration::tokens(result).format(out, config, format)
    }
}

impl SignatureItem {
    /// Construct a bodyless function signature, suitable for an interface.
    #[must_use]
    pub fn new(
        modifiers: &str,
        name: &str,
        parameters: &[Parameter<'_>],
        return_type: Option<&str>,
    ) -> Self {
        SignatureItem {
            modifiers: modifiers.to_owned(),
            name: name.to_owned(),
            parameters: parameters
                .iter()
                .map(|p| OwnedParameter {
                    name: p.name.to_owned(),
                    ty: p.ty.map(str::to_owned),
                    default: p.default.map(str::to_owned),
                })
                .collect(),
            return_type: return_type.map(str::to_owned),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        modifiers: &str,
        name: &str,
        parameters: &[Parameter<'_>],
        return_type: Option<&str>,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, name, parameters, return_type));
        result
    }
}
