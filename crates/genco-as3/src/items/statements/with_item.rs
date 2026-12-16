//! `WithItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `with_` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WithItem {
    pub object: Tokens,
    pub body: Tokens,
}

impl ItemFormat for WithItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let object = &this.object;
            let body = &this.body;
            crate::ConditionalBlockItem::tokens("with", object, body)
        };
        tokens.format(out, config, format)
    }
}

impl WithItem {
    /// Construct a `with` statement.
    #[must_use]
    pub fn new(object: &Tokens, body: &Tokens) -> Self {
        WithItem {
            object: object.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(object: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(object, body));
        result
    }
}
