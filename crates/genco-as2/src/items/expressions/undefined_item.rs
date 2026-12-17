//! `UndefinedItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// The `undefined` literal identifier (FFDec emits it for uninitialized
/// values and `ActionPush` undefined constants).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UndefinedItem {}

impl ItemFormat for UndefinedItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut result = Tokens::new();
        result.append("undefined");
        crate::Expression::tokens(result).format(out, config, format)
    }
}

impl Default for UndefinedItem {
    fn default() -> Self {
        Self::new()
    }
}

impl UndefinedItem {
    /// Construct the `undefined` literal.
    #[must_use]
    pub fn new() -> Self {
        UndefinedItem {}
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens() -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new());
        result
    }
}
