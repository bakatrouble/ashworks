//! `CallItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A call expression with separately formatted arguments.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CallItem {
    pub callee: Tokens,
    pub arguments: Vec<Tokens>,
}

impl ItemFormat for CallItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append(&self.callee);
        tokens.append("(");
        for (index, argument) in self.arguments.iter().enumerate() {
            if index != 0 {
                tokens.append(config.comma());
            }
            tokens.append(argument);
        }
        tokens.append(")");
        tokens.format(out, config, format)
    }
}

impl CallItem {
    /// Construct a call expression from a callee and argument token streams.
    /// Group a compound callee explicitly with [`crate::helpers::group`].
    #[must_use]
    pub fn new(callee: &Tokens, arguments: &[Tokens]) -> Self {
        CallItem {
            callee: callee.clone(),
            arguments: arguments.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(callee: &Tokens, arguments: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(callee, arguments));
        result
    }
}
