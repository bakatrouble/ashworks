//! `EmptyItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `empty` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmptyItem {}

impl ItemFormat for EmptyItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let tokens: Tokens = {
            let mut result = Tokens::new();
            result.append(";");
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl Default for EmptyItem {
    fn default() -> Self {
        Self::new()
    }
}

impl EmptyItem {
    /// Construct an empty statement.
    #[must_use]
    pub fn new() -> Self {
        EmptyItem {}
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens() -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new());
        result
    }
}
