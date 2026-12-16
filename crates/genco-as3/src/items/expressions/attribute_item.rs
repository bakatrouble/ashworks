//! `AttributeItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `attribute` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AttributeItem {
    pub name: String,
}

impl ItemFormat for AttributeItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let name = this.name.as_str();
            let mut result = Tokens::new();
            result.append("@");
            result.append(name.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl AttributeItem {
    /// Construct an E4X attribute selector, e.g. `@id` or `@*`.
    /// The selector is trusted AS3 source.
    #[must_use]
    pub fn new(name: &str) -> Self {
        AttributeItem {
            name: name.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name));
        result
    }
}
