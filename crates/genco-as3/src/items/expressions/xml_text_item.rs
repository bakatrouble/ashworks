//! `XmlTextItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `xml_text` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct XmlTextItem {
    pub value: String,
}

impl ItemFormat for XmlTextItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut escaped = String::new();
        for ch in self.value.chars() {
            match ch {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                '\r' => escaped.push_str("&#xD;"),
                '{' => escaped.push_str("&#x7B;"),
                '}' => escaped.push_str("&#x7D;"),
                _ => escaped.push(ch),
            }
        }
        let mut result = Tokens::new();
        result.append(escaped);
        crate::Expression::tokens(result).format(out, config, format)
    }
}

impl XmlTextItem {
    /// Escape text for an E4X literal, including braces that would otherwise begin
    /// an embedded AS3 expression. The caller must supply valid XML characters.
    #[must_use]
    pub fn new(value: &str) -> Self {
        XmlTextItem {
            value: value.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value));
        result
    }
}
