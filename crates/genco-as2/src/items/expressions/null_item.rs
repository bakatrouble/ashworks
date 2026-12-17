//! `NullItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// The `null` literal identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NullItem {}

impl ItemFormat for NullItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut result = Tokens::new();
        result.append("null");
        crate::Expression::tokens(result).format(out, config, format)
    }
}

impl Default for NullItem {
    fn default() -> Self {
        Self::new()
    }
}

impl NullItem {
    /// Construct the `null` literal.
    #[must_use]
    pub fn new() -> Self {
        NullItem {}
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens() -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new());
        result
    }
}
