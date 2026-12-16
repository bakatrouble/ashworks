//! `ExpressionStatementItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `expression` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExpressionStatementItem {
    pub expression: Tokens,
}

impl ItemFormat for ExpressionStatementItem {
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
            result.append(expression);
            result.append(config.semicolon());
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Turn an expression into an expression statement. Expressions which are
/// ambiguous at statement start, such as object and function literals, must
/// be explicitly grouped with [`crate::helpers::group`].
impl ExpressionStatementItem {
    #[must_use]
    pub fn new(expression: &Tokens) -> Self {
        ExpressionStatementItem {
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
