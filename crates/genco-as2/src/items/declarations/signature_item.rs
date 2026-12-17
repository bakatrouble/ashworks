//! `SignatureItem` language item.

use super::function_item::{OwnedParameter, Parameter, function_header};
use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `signature` declaration language item: a bodyless function
/// signature terminated by the configured semicolon, as used inside AS2
/// interfaces and intrinsic classes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignatureItem {
    pub modifiers: String,
    pub name: String,
    pub getter: bool,
    pub setter: bool,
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
        let mut header = function_header(
            config,
            &self.modifiers,
            &self.name,
            self.getter,
            self.setter,
            &self.parameters,
            self.return_type.as_deref(),
        );
        header.push_str(config.semicolon());
        let mut result = Tokens::new();
        result.append(header);
        crate::Declaration::tokens(result).format(out, config, format)
    }
}

impl SignatureItem {
    /// Construct a bodyless function signature, suitable for an interface
    /// or an intrinsic class.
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
            getter: false,
            setter: false,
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

    /// Mark this signature as a getter (`function get name()`).
    #[must_use]
    pub fn with_getter(mut self) -> Self {
        self.getter = true;
        self
    }

    /// Mark this signature as a setter (`function set name(value)`).
    #[must_use]
    pub fn with_setter(mut self) -> Self {
        self.setter = true;
        self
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
