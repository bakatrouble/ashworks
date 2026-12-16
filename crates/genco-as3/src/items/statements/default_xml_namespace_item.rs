//! `DefaultXmlNamespaceItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `default_xml_namespace` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefaultXmlNamespaceItem {
    pub value: Tokens,
}

impl ItemFormat for DefaultXmlNamespaceItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let value = &this.value;
            let mut result = Tokens::new();
            result.append("default xml namespace = ");
            result.append(value);
            result.append(config.semicolon());
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl DefaultXmlNamespaceItem {
    /// Construct a default XML namespace directive.
    #[must_use]
    pub fn new(value: &Tokens) -> Self {
        DefaultXmlNamespaceItem {
            value: value.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value));
        result
    }
}
