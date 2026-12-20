//! `Text` XML language item and text helper.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use core::fmt::Write as _;
use genco::fmt;

/// XML character data escaped when formatted as a standalone XML token.
/// The value must contain only characters permitted by the XML version used.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Text(pub String);

impl Text {
    /// Construct a text item from unescaped XML character data.
    #[must_use]
    pub fn new(value: &str) -> Self {
        Text(value.to_owned())
    }

    /// Construct escaped XML character data wrapped in a token stream.
    #[must_use]
    pub fn tokens(value: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value));
        result
    }
}

impl ItemFormat for Text {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        for ch in self.0.chars() {
            match ch {
                '&' => out.write_str("&amp;")?,
                '<' => out.write_str("&lt;")?,
                '>' => out.write_str("&gt;")?,
                '\r' => out.write_str("&#xD;")?,
                _ => out.write_char(ch)?,
            }
        }
        Ok(())
    }
}
