//! `SequenceItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `sequence` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SequenceItem {
    pub items: Vec<Tokens>,
}

impl ItemFormat for SequenceItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let items = this.items.as_slice();
            let mut result = Tokens::new();
            for (index, item) in items.iter().enumerate() {
                if index != 0 {
                    result.push();
                }
                result.append(item);
            }
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Join statements or declarations, each starting on its own line.
impl SequenceItem {
    #[must_use]
    pub fn new(items: &[Tokens]) -> Self {
        SequenceItem {
            items: items.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(items: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(items));
        result
    }
}
