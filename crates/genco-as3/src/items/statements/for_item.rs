//! `ForItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `for_` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ForItem {
    pub initial: Tokens,
    pub condition: Tokens,
    pub update: Tokens,
    pub body: Tokens,
}

impl ItemFormat for ForItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let initial = &this.initial;
            let condition = &this.condition;
            let update = &this.update;
            let body = &this.body;
            let separator = if config.insert_space_for_loop_semicolon {
                "; "
            } else {
                ";"
            };
            let mut header = Tokens::new();
            header.append(initial);
            header.append(separator);
            header.append(condition);
            header.append(separator);
            header.append(update);
            crate::ConditionalBlockItem::tokens("for", &header, body)
        };
        tokens.format(out, config, format)
    }
}

impl ForItem {
    /// Construct a `for` loop from its three header fragments and body.
    /// The fragments omit the separating semicolons.
    #[must_use]
    pub fn new(initial: &Tokens, condition: &Tokens, update: &Tokens, body: &Tokens) -> Self {
        ForItem {
            initial: initial.clone(),
            condition: condition.clone(),
            update: update.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(initial: &Tokens, condition: &Tokens, update: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(initial, condition, update, body));
        result
    }
}
