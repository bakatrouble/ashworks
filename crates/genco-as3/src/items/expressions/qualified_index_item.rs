//! `QualifiedIndexItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `qualified_index` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QualifiedIndexItem {
    pub namespace: String,
    pub key: Tokens,
}

impl ItemFormat for QualifiedIndexItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let namespace = this.namespace.as_str();
            let key = &this.key;
            let mut result = Tokens::new();
            result.append(namespace.to_owned());
            result.append("::[");
            result.append(key);
            result.append("]");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl QualifiedIndexItem {
    /// Construct a qualified computed name such as `ns::[key]`.
    /// `namespace` is trusted AS3 source.
    #[must_use]
    pub fn new(namespace: &str, key: &Tokens) -> Self {
        QualifiedIndexItem {
            namespace: namespace.to_owned(),
            key: key.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(namespace: &str, key: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(namespace, key));
        result
    }
}
