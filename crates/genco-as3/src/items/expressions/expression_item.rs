//! `Expression` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A composable expression represented by its Genco token stream.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Expression(pub Tokens);

impl Expression {
    /// Construct the item around a token stream.
    #[must_use]
    pub fn new(tokens: Tokens) -> Self {
        Expression(tokens)
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(tokens: Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(tokens));
        result
    }
}

impl ItemFormat for Expression {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        self.0.format(out, config, format)
    }
}
