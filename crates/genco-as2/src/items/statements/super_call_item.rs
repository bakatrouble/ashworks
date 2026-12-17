//! `SuperCallItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `super_call` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SuperCallItem {
    pub arguments: Vec<Tokens>,
}

impl ItemFormat for SuperCallItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let arguments = this.arguments.as_slice();
            let mut callee = Tokens::new();
            callee.append("super");
            crate::Expression::tokens(crate::CallItem::tokens(&callee, arguments))
        };
        tokens.format(out, config, format)
    }
}

impl SuperCallItem {
    /// Construct a `super` constructor call statement.
    #[must_use]
    pub fn new(arguments: &[Tokens]) -> Self {
        SuperCallItem {
            arguments: arguments.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(arguments: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(arguments));
        result
    }
}
