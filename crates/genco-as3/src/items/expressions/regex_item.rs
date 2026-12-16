//! `RegexItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `regex` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegexItem {
    pub pattern: String,
    pub flags: String,
}

impl ItemFormat for RegexItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let pattern = this.pattern.as_str();
            let flags = this.flags.as_str();
            let mut result = Tokens::new();
            result.append("/");
            result.append(pattern.to_owned());
            result.append("/");
            result.append(flags.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl RegexItem {
    /// Construct a regular-expression literal. The pattern and flags are trusted
    /// source: the caller must escape delimiters and provide valid flags.
    #[must_use]
    pub fn new(pattern: &str, flags: &str) -> Self {
        RegexItem {
            pattern: pattern.to_owned(),
            flags: flags.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(pattern: &str, flags: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(pattern, flags));
        result
    }
}
