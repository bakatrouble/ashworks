//! `ForInItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `for_in` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ForInItem {
    pub binding: Tokens,
    pub collection: Tokens,
    pub each: bool,
    pub body: Tokens,
}

impl ItemFormat for ForInItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let binding = &this.binding;
            let collection = &this.collection;
            let each = this.each;
            let body = &this.body;
            let mut header = Tokens::new();
            header.append(binding);
            header.append(" in ");
            header.append(collection);
            crate::ConditionalBlockItem::tokens(
                if each { "for each" } else { "for" },
                &header,
                body,
            )
        };
        tokens.format(out, config, format)
    }
}

impl ForInItem {
    /// Construct a `for in` or `for each in` loop. The binding is trusted source,
    /// for example `var item:Object`, and does not include `in`.
    #[must_use]
    pub fn new(binding: &Tokens, collection: &Tokens, each: bool, body: &Tokens) -> Self {
        ForInItem {
            binding: binding.clone(),
            collection: collection.clone(),
            each,
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(binding: &Tokens, collection: &Tokens, each: bool, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(binding, collection, each, body));
        result
    }
}
