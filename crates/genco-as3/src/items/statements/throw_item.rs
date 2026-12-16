//! `ThrowItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `throw` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThrowItem {
    pub value: Tokens,
}

impl ItemFormat for ThrowItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let value = &this.value;
            let mut result = Tokens::new();
            result.append("throw ");
            result.append(value);
            result.append(config.semicolon());
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl ThrowItem {
    /// Construct a throw statement.
    #[must_use]
    pub fn new(value: &Tokens) -> Self {
        ThrowItem {
            value: value.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value));
        result
    }
}
