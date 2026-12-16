//! `NewItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `new_` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NewItem {
    pub constructor: String,
    pub arguments: Vec<Tokens>,
}

impl ItemFormat for NewItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let constructor = this.constructor.as_str();
            let arguments = this.arguments.as_slice();
            let mut callee = Tokens::new();
            callee.append(constructor.to_owned());
            let mut result = Tokens::new();
            result.append("new ");
            result.append(crate::CallItem::tokens(&callee, arguments));
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl NewItem {
    /// Construct a `new` expression. `constructor` is trusted AS3 source, for
    /// example `Widget` or `Vector.<String>`.
    #[must_use]
    pub fn new(constructor: &str, arguments: &[Tokens]) -> Self {
        NewItem {
            constructor: constructor.to_owned(),
            arguments: arguments.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(constructor: &str, arguments: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(constructor, arguments));
        result
    }
}
