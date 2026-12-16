//! `IncludeItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `include` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IncludeItem {
    pub path: String,
}

impl ItemFormat for IncludeItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let path = this.path.as_str();
            let mut result = Tokens::new();
            result.append("include ");
            result.append(genco::tokens::quoted(path));
            result.append(config.semicolon());
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Emit an include directive. The path is quoted and escaped as an AS3 string.
impl IncludeItem {
    #[must_use]
    pub fn new(path: &str) -> Self {
        IncludeItem {
            path: path.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(path: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(path));
        result
    }
}
