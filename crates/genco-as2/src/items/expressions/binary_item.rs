//! `BinaryItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A binary expression. The operator is trusted AS2 source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BinaryItem {
    pub left: Tokens,
    pub operator: String,
    pub right: Tokens,
}

impl ItemFormat for BinaryItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let spaced = config.insert_space_binary_operators
            || self
                .operator
                .chars()
                .any(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let mut tokens = Tokens::new();
        tokens.append(crate::GroupItem::tokens(&self.left));
        if spaced {
            tokens.append(" ");
        }
        tokens.append(self.operator.clone());
        if spaced {
            tokens.append(" ");
        }
        tokens.append(crate::GroupItem::tokens(&self.right));
        tokens.format(out, config, format)
    }
}

impl BinaryItem {
    /// Construct a binary expression. `operator` is trusted AS2 source.
    #[must_use]
    pub fn new(left: &Tokens, operator: &str, right: &Tokens) -> Self {
        BinaryItem {
            left: left.clone(),
            operator: operator.to_owned(),
            right: right.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(left: &Tokens, operator: &str, right: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(left, operator, right));
        result
    }
}
