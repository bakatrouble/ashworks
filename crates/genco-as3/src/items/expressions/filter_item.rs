//! `FilterItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `filter` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilterItem {
    pub base: Tokens,
    pub condition: Tokens,
}

impl ItemFormat for FilterItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let base = &this.base;
            let condition = &this.condition;
            let mut result = crate::GroupItem::tokens(base);
            result.append(".(");
            result.append(condition);
            result.append(")");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl FilterItem {
    /// Construct an E4X filter expression, such as `xml.(price > 1)`.
    #[must_use]
    pub fn new(base: &Tokens, condition: &Tokens) -> Self {
        FilterItem {
            base: base.clone(),
            condition: condition.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(base: &Tokens, condition: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(base, condition));
        result
    }
}
