//! `ReturnItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A return statement.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReturnItem {
    pub value: Option<Tokens>,
}

impl ItemFormat for ReturnItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("return");
        if let Some(value) = &self.value {
            tokens.append(" ");
            tokens.append(value);
        }
        tokens.append(config.semicolon());
        tokens.format(out, config, format)
    }
}

impl ReturnItem {
    /// Construct a return statement, with or without a value.
    #[must_use]
    pub fn new(value: Option<&Tokens>) -> Self {
        ReturnItem {
            value: value.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: Option<&Tokens>) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value));
        result
    }
}
