//! `EmptyElement` XML language item and self-closing element helpers.

use super::element_item::{Attribute, OwnedAttribute};
use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use core::fmt::Write as _;
use genco::fmt;

/// A standalone self-closing XML element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmptyElement {
    pub name: String,
    pub attributes: Vec<OwnedAttribute>,
}

impl EmptyElement {
    /// Construct a self-closing XML element.
    #[must_use]
    pub fn new(name: &str, attributes: &[Attribute<'_>]) -> Self {
        EmptyElement {
            name: name.to_owned(),
            attributes: attributes
                .iter()
                .map(|attribute| OwnedAttribute {
                    name: attribute.name.to_owned(),
                    value: attribute.value.to_owned(),
                })
                .collect(),
        }
    }

    /// Construct a self-closing XML element wrapped in a token stream.
    #[must_use]
    pub fn tokens(name: &str, attributes: &[Attribute<'_>]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name, attributes));
        result
    }
}

impl ItemFormat for EmptyElement {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        _format: &(),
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
        if config.empty_element_space {
            out.write_str(" />")
        } else {
            out.write_str("/>")
        }
    }
}
