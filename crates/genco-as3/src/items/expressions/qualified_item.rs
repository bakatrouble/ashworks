//! `QualifiedItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `qualified` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QualifiedItem {
    pub namespace: String,
    pub name: String,
}

impl ItemFormat for QualifiedItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let namespace = this.namespace.as_str();
            let name = this.name.as_str();
            let mut result = Tokens::new();
            result.append(namespace.to_owned());
            result.append("::");
            result.append(name.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl QualifiedItem {
    /// Construct a namespace-qualified identifier or member name.
    /// Both names are trusted AS3 source.
    #[must_use]
    pub fn new(namespace: &str, name: &str) -> Self {
        QualifiedItem {
            namespace: namespace.to_owned(),
            name: name.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(namespace: &str, name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(namespace, name));
        result
    }
}
