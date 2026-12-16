//! `WhileItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `while_` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WhileItem {
    pub condition: Tokens,
    pub body: Tokens,
}

impl ItemFormat for WhileItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let condition = &this.condition;
            let body = &this.body;
            crate::ConditionalBlockItem::tokens("while", condition, body)
        };
        tokens.format(out, config, format)
    }
}

impl WhileItem {
    /// Construct a `while` loop.
    #[must_use]
    pub fn new(condition: &Tokens, body: &Tokens) -> Self {
        WhileItem {
            condition: condition.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(condition: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(condition, body));
        result
    }
}
