//! `BreakItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `break_` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BreakItem {
    pub label: Option<String>,
}

impl ItemFormat for BreakItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("break");
        if let Some(label) = &self.label {
            tokens.append(" ");
            tokens.append(label.clone());
        }
        tokens.append(config.semicolon());
        crate::Statement::tokens(tokens).format(out, config, format)
    }
}

impl BreakItem {
    /// Construct a `break` statement with an optional trusted label.
    #[must_use]
    pub fn new(label: Option<&str>) -> Self {
        BreakItem {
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
