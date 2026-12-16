//! `ObjectItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `object` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectItem {
    pub fields: Vec<(Tokens, Tokens)>,
}

impl ItemFormat for ObjectItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let fields = this.fields.as_slice();
            let mut result = Tokens::new();
            result.append("{");
            for (index, (key, value)) in fields.iter().enumerate() {
                if index != 0 {
                    result.append(config.comma());
                }
                result.append(key);
                result.append(": ");
                result.append(value);
            }
            result.append("}");
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl ObjectItem {
    /// Construct an object literal from key and value token streams.
    ///
    /// Keys may be identifiers, quoted strings, or numeric literals.
    #[must_use]
    pub fn new(fields: &[(Tokens, Tokens)]) -> Self {
        ObjectItem {
            fields: fields.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(fields: &[(Tokens, Tokens)]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(fields));
        result
    }
}
