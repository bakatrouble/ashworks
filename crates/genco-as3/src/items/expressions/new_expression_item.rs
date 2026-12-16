//! `NewExpressionItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `new_expression` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NewExpressionItem {
    pub constructor: Tokens,
    pub arguments: Vec<Tokens>,
}

impl ItemFormat for NewExpressionItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let constructor = &this.constructor;
            let arguments = this.arguments.as_slice();
            let mut result = Tokens::new();
            result.append("new ");
            result.append(crate::CallItem::tokens(constructor, arguments));
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl NewExpressionItem {
    /// Construct a `new` expression from a constructor token stream.
    /// The constructor must already be grouped when its syntax requires it.
    #[must_use]
    pub fn new(constructor: &Tokens, arguments: &[Tokens]) -> Self {
        NewExpressionItem {
            constructor: constructor.clone(),
            arguments: arguments.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(constructor: &Tokens, arguments: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(constructor, arguments));
        result
    }
}
