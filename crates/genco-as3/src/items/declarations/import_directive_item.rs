//! `ImportDirectiveItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `import` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportDirectiveItem {
    pub name: String,
    /// Emit the terminating semicolon (subject to the formatter's
    /// semicolon option). Some reference templates emit specific
    /// imports unterminated (ASI-reliant, e.g. `PreLink`'s
    /// `flash.system.Security` and library `flash.events.Event`
    /// lines); `false` reproduces that shape token-for-token.
    pub terminated: bool,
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
            if this.terminated {
                result.append(crate::Import(name.to_owned()));
            } else {
                result.append(format!("import {name}"));
            }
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
            terminated: true,
        }
    }

    /// Construct an import directive without a terminating semicolon
    /// (ASI-reliant), for templates that emit specific imports bare.
    #[must_use]
    pub fn new_unterminated(name: &str) -> Self {
        ImportDirectiveItem {
            name: name.to_owned(),
            terminated: false,
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name));
        result
    }

    /// Construct an unterminated import item and wrap it in a token stream.
    #[must_use]
    pub fn tokens_unterminated(name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new_unterminated(name));
        result
    }
}
