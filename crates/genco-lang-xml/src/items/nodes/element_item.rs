//! `Element` XML language item and element helpers.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use core::fmt::Write as _;
use genco::fmt;

/// A standalone XML element with unescaped attribute values.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<OwnedAttribute>,
    pub body: Tokens,
}

/// Owned XML attribute for custom language items.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OwnedAttribute {
    pub name: String,
    pub value: String,
}

/// An XML attribute with a trusted name and an unescaped value.
pub struct Attribute<'a> {
    pub name: &'a str,
    pub value: &'a str,
}

impl Element {
    /// Construct an element with explicitly supplied content.
    ///
    /// `name` and attribute names are trusted XML names. An empty body
    /// produces paired tags; use [`crate::EmptyElement::new`] for self-closing
    /// syntax.
    #[must_use]
    pub fn new(name: &str, attributes: &[Attribute<'_>], body: &Tokens) -> Self {
        Element {
            name: name.to_owned(),
            attributes: attributes
                .iter()
                .map(|attribute| OwnedAttribute {
                    name: attribute.name.to_owned(),
                    value: attribute.value.to_owned(),
                })
                .collect(),
            body: body.clone(),
        }
    }

    /// Construct an element wrapped in a token stream.
    #[must_use]
    pub fn tokens(name: &str, attributes: &[Attribute<'_>], body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name, attributes, body));
        result
    }
}

impl ItemFormat for Element {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        out.write_str("<")?;
        out.write_str(&self.name)?;
        for attribute in &self.attributes {
            out.write_str(" ")?;
            out.write_str(&attribute.name)?;
            out.write_str("=")?;
            out.write_char(config.attribute_quote.opening())?;
            for ch in attribute.value.chars() {
                match ch {
                    '&' => out.write_str("&amp;")?,
                    '<' => out.write_str("&lt;")?,
                    '>' => out.write_str("&gt;")?,
                    '\t' => out.write_str("&#x9;")?,
                    '\n' => out.write_str("&#xA;")?,
                    '\r' => out.write_str("&#xD;")?,
                    other => {
                        if let Some(escaped) = config.attribute_quote.escape(other) {
                            out.write_str(escaped)?;
                        } else {
                            out.write_char(other)?;
                        }
                    }
                }
            }
            out.write_char(config.attribute_quote.closing())?;
        }
        out.write_str(">")?;
        self.body.format(out, config, format)?;
        out.write_str("</")?;
        out.write_str(&self.name)?;
        out.write_str(">")
    }
}
