//! `StrictItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// The AS2 `#strict` directive line (FFDec `StrictModeActionItem`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StrictItem {}

impl ItemFormat for StrictItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut result = Tokens::new();
        result.append("#strict");
        crate::Declaration::tokens(result).format(out, config, format)
    }
}

impl Default for StrictItem {
    fn default() -> Self {
        Self::new()
    }
}

impl StrictItem {
    /// Construct a `#strict` directive.
    #[must_use]
    pub fn new() -> Self {
        StrictItem {}
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens() -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new());
        result
    }
}
