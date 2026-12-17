//! `ContinueItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `continue_` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContinueItem {
    pub label: Option<String>,
}

impl ItemFormat for ContinueItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("continue");
        if let Some(label) = &self.label {
            tokens.append(" ");
            tokens.append(label.clone());
        }
        tokens.append(config.semicolon());
        crate::Statement::tokens(tokens).format(out, config, format)
    }
}

impl ContinueItem {
    /// Construct a `continue` statement with an optional trusted label.
    #[must_use]
    pub fn new(label: Option<&str>) -> Self {
        ContinueItem {
            label: label.map(str::to_owned),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(label: Option<&str>) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(label));
        result
    }
}
