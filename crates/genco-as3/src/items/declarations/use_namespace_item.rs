//! `UseNamespaceItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `use_namespace` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UseNamespaceItem {
    pub name: String,
}

impl ItemFormat for UseNamespaceItem {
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
            result.append("use namespace ");
            result.append(name.to_owned());
            result.append(config.semicolon());
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Emit a `use namespace` directive for a trusted namespace name.
impl UseNamespaceItem {
    #[must_use]
    pub fn new(name: &str) -> Self {
        UseNamespaceItem {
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
