//! `PrefixItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `prefix` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrefixItem {
    pub operator: String,
    pub operand: Tokens,
}

impl ItemFormat for PrefixItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let operator = this.operator.as_str();
            let operand = &this.operand;
            let mut result = Tokens::new();
            result.append(operator.to_owned());
            result.append(" ");
            if matches!(operator, "++" | "--") {
                result.append(operand);
            } else {
                result.append(crate::GroupItem::tokens(operand));
            }
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl PrefixItem {
    /// Construct a prefix expression such as `!value` or `typeof value`.
    /// Increment and decrement operands are emitted without grouping and must be
    /// valid assignable AS2 expressions.
    #[must_use]
    pub fn new(operator: &str, operand: &Tokens) -> Self {
        PrefixItem {
            operator: operator.to_owned(),
            operand: operand.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(operator: &str, operand: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(operator, operand));
        result
    }
}
