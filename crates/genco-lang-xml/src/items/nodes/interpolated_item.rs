//! `Interpolated` XML language item and interpolation constructor.

use super::node_item::Part;
use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens, Xml};
use core::fmt::Write as _;
use genco::fmt;

/// A sequence of trusted markup and brace-delimited XML expressions.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Interpolated {
    pub parts: Vec<OwnedPart>,
}

/// An owned raw-markup or embedded-expression part.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwnedPart {
    Markup(String),
    Expression(Tokens),
}

impl Interpolated {
    /// Construct a sequence of trusted markup and brace-delimited XML
    /// expressions.
    #[must_use]
    pub fn new(parts: &[Part<'_, Xml>]) -> Self {
        let parts = parts
            .iter()
            .map(|part| match part {
                Part::Markup(text) => OwnedPart::Markup((*text).to_owned()),
                Part::Expression(expression) => OwnedPart::Expression((*expression).clone()),
            })
            .collect();
        Interpolated { parts }
    }

    /// Construct an interpolated sequence wrapped in a token stream.
    #[must_use]
    pub fn tokens(parts: &[Part<'_, Xml>]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(parts));
        result
    }
}

impl ItemFormat for Interpolated {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        for part in &self.parts {
            match part {
                OwnedPart::Markup(text) => out.write_str(text)?,
                OwnedPart::Expression(expression) => {
                    out.write_str("{")?;
                    expression.format(out, config, format)?;
                    out.write_str("}")?;
                }
            }
        }
        Ok(())
    }
}
