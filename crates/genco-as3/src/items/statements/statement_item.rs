//! `Statement` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A composable statement represented by its Genco token stream.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Statement(pub Tokens);

impl Statement {
    /// Construct the item around a token stream.
    #[must_use]
    pub fn new(tokens: Tokens) -> Self {
        Statement(tokens)
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(tokens: Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(tokens));
        result
    }
}

impl ItemFormat for Statement {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        self.0.format(out, config, format)
    }
}
