//! `ComputedAttributeItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `computed_attribute` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComputedAttributeItem {
    pub expression: Tokens,
}

impl ItemFormat for ComputedAttributeItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let expression = &this.expression;
            let mut result = Tokens::new();
            result.append("@[");
            result.append(expression);
            result.append("]");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl ComputedAttributeItem {
    /// Construct a computed E4X attribute selector, `@[expression]`.
    #[must_use]
    pub fn new(expression: &Tokens) -> Self {
        ComputedAttributeItem {
            expression: expression.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(expression: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(expression));
        result
    }
}
