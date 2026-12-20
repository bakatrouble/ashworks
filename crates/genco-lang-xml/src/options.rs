//! Formatting options for standalone XML generation.

use crate::Tokens;
use genco::fmt;

/// Attribute-value quote style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AttributeQuote {
    /// Wrap attribute values in double quotes.
    #[default]
    Double,
    /// Wrap attribute values in single quotes.
    Single,
}

impl AttributeQuote {
    pub(crate) fn opening(self) -> char {
        match self {
            Self::Double => '"',
            Self::Single => '\'',
        }
    }

    pub(crate) fn closing(self) -> char {
        self.opening()
    }

    pub(crate) fn escape(self, ch: char) -> Option<&'static str> {
        match (self, ch) {
            (Self::Double, '"') => Some("&quot;"),
            (Self::Single, '\'') => Some("&apos;"),
            _ => None,
        }
    }
}

/// Formatting options passed as Genco's XML language `Config`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatOptions {
    /// Quote style used around XML attribute values (default double quotes).
    pub attribute_quote: AttributeQuote,
    /// Put a space before the closing `/>` of self-closing elements
    /// (`<item />` instead of `<item/>`; default false).
    pub empty_element_space: bool,
    /// End file output with a trailing newline (default true). Genco's stock
    /// `to_file_string` always emits a trailing newline; use
    /// [`FormatOptions::format_file`] to honor this option.
    pub insert_final_new_line: bool,
    /// Spaces per indentation level for the token stream's genco
    /// indent/push tokens (default 4, the genco language default, so
    /// output is unchanged unless a caller opts into a width). The
    /// XML items themselves insert no layout whitespace; callers
    /// that want pretty output place indent/push tokens in the
    /// stream and set this width (0 keeps the line breaks with no
    /// leading spaces).
    pub indent_size: usize,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            attribute_quote: AttributeQuote::Double,
            empty_element_space: false,
            insert_final_new_line: true,
            indent_size: 4,
        }
    }
}

impl FormatOptions {
    /// Genco formatter configuration for XML output.
    #[must_use]
    pub fn genco_fmt_config(&self) -> fmt::Config {
        fmt::Config::from_lang::<crate::Xml>()
            .with_indentation(fmt::Indentation::Space(self.indent_size))
    }

    /// Format tokens with these options, without a trailing line.
    pub fn format(&self, tokens: &Tokens) -> fmt::Result<String> {
        let fmt = self.genco_fmt_config();
        let mut writer = fmt::FmtWriter::new(String::new());
        {
            let mut formatter = writer.as_formatter(&fmt);
            tokens.format(&mut formatter, self, &())?;
        }
        Ok(writer.into_inner())
    }

    /// Format tokens as a file, honoring `insert_final_new_line`.
    pub fn format_file(&self, tokens: &Tokens) -> fmt::Result<String> {
        let mut output = self.format(tokens)?;
        if self.insert_final_new_line && !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        Ok(output)
    }
}
