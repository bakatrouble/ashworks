//! `DescendantsItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `descendants` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DescendantsItem {
    pub base: Tokens,
    pub selector: String,
}

impl ItemFormat for DescendantsItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let base = &this.base;
            let selector = this.selector.as_str();
            let mut result = crate::GroupItem::tokens(base);
            result.append("..");
            result.append(selector.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl DescendantsItem {
    /// Construct an E4X descendant access. `selector` is trusted AS3 source,
    /// for example `item`, `*`, or `@id`.
    #[must_use]
    pub fn new(base: &Tokens, selector: &str) -> Self {
        DescendantsItem {
            base: base.clone(),
            selector: selector.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(base: &Tokens, selector: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(base, selector));
        result
    }
}
