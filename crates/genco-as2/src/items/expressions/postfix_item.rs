//! `PostfixItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `postfix` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PostfixItem {
    pub operand: Tokens,
    pub operator: String,
}

impl ItemFormat for PostfixItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let operand = &this.operand;
            let operator = this.operator.as_str();
            let mut result = Tokens::new();
            result.append(operand);
            result.append(operator.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl PostfixItem {
    /// Construct a postfix expression such as `value++`. The operator and
    /// operand must form a valid assignable AS2 expression; group a compound
    /// operand explicitly when needed.
    #[must_use]
    pub fn new(operand: &Tokens, operator: &str) -> Self {
        PostfixItem {
            operand: operand.clone(),
            operator: operator.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(operand: &Tokens, operator: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(operand, operator));
        result
    }
}
