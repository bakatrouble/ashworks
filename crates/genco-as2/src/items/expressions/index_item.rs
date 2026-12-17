//! `IndexItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `index` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IndexItem {
    pub object: Tokens,
    pub key: Tokens,
}

impl ItemFormat for IndexItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let object = &this.object;
            let key = &this.key;
            let mut result = crate::GroupItem::tokens(object);
            result.append("[");
            result.append(key);
            result.append("]");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl IndexItem {
    /// Construct an indexed property access.
    #[must_use]
    pub fn new(object: &Tokens, key: &Tokens) -> Self {
        IndexItem {
            object: object.clone(),
            key: key.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(object: &Tokens, key: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(object, key));
        result
    }
}
