//! `ArrayItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An array literal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArrayItem {
    pub elements: Vec<Tokens>,
}

impl ItemFormat for ArrayItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("[");
        for (index, element) in self.elements.iter().enumerate() {
            if index != 0 {
                tokens.append(config.comma());
            }
            tokens.append(element);
        }
        tokens.append("]");
        tokens.format(out, config, format)
    }
}

impl ArrayItem {
    /// Construct an array literal.
    #[must_use]
    pub fn new(elements: &[Tokens]) -> Self {
        ArrayItem {
            elements: elements.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(elements: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(elements));
        result
    }
}
