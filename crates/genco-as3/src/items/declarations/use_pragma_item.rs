//! `UsePragmaItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `use_pragma` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UsePragmaItem {
    pub items: Tokens,
}

impl ItemFormat for UsePragmaItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let items = &this.items;
            let mut result = Tokens::new();
            result.append("use ");
            result.append(items);
            result.append(config.semicolon());
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl UsePragmaItem {
    /// Construct a `use` pragma from trusted AS3 source after the keyword.
    #[must_use]
    pub fn new(items: &Tokens) -> Self {
        UsePragmaItem {
            items: items.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(items: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(items));
        result
    }
}
