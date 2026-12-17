//! `CommaItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `comma` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommaItem {
    pub expressions: Vec<Tokens>,
}

impl ItemFormat for CommaItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let expressions = this.expressions.as_slice();
            let mut result = Tokens::new();
            result.append("(");
            for (index, expression) in expressions.iter().enumerate() {
                if index != 0 {
                    result.append(config.comma());
                }
                result.append(expression);
            }
            result.append(")");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl CommaItem {
    /// Construct a parenthesized comma expression.
    #[must_use]
    pub fn new(expressions: &[Tokens]) -> Self {
        CommaItem {
            expressions: expressions.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(expressions: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(expressions));
        result
    }
}
