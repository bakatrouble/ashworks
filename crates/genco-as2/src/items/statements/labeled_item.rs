//! `LabeledItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `labeled` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabeledItem {
    pub label: String,
    pub statement: Tokens,
}

impl ItemFormat for LabeledItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let label = this.label.as_str();
            let statement = &this.statement;
            let mut result = Tokens::new();
            result.append(label.to_owned());
            result.append(": ");
            result.append(statement);
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Attach a trusted label to a statement.
impl LabeledItem {
    #[must_use]
    pub fn new(label: &str, statement: &Tokens) -> Self {
        LabeledItem {
            label: label.to_owned(),
            statement: statement.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(label: &str, statement: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(label, statement));
        result
    }
}
