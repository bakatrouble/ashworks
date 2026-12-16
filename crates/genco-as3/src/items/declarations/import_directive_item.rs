//! `ImportDirectiveItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `import` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportDirectiveItem {
    pub name: String,
}

impl ItemFormat for ImportDirectiveItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let name = this.name.as_str();
            let mut result = Tokens::new();
            result.append(crate::Import(name.to_owned()));
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl ImportDirectiveItem {
    /// Construct an import directive from a trusted qualified name or wildcard.
    #[must_use]
    pub fn new(name: &str) -> Self {
        ImportDirectiveItem {
            name: name.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name));
        result
    }
}
