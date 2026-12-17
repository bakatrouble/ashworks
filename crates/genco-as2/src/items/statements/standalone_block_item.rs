//! `StandaloneBlockItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `block` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StandaloneBlockItem {
    pub body: Tokens,
}

impl ItemFormat for StandaloneBlockItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        if config.collapse_empty_blocks && self.body.is_empty() {
            tokens.append("{}");
        } else {
            tokens.append("{");
            tokens.indent();
            tokens.append(&self.body);
            tokens.unindent();
            tokens.append("}");
        }
        crate::Statement::tokens(tokens).format(out, config, format)
    }
}

impl StandaloneBlockItem {
    /// Construct a standalone block statement.
    #[must_use]
    pub fn new(body: &Tokens) -> Self {
        StandaloneBlockItem { body: body.clone() }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(body));
        result
    }
}
