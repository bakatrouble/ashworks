//! Language-independent XML token construction for Genco.
//!
//! Names and raw markup are trusted XML source. Text and attribute values are
//! escaped; callers must supply characters permitted by their XML version.
//! Functions do not insert layout whitespace inside elements.
//! XML text escaping does not escape host-language interpolation delimiters:
//! when generating E4X, escape literal braces separately.
//! [`Text`], [`Element`], [`EmptyElement`], [`Interpolated`] and [`Node`] are
//! custom language items for standalone XML. Their `new` constructors build
//! items and `tokens` constructors wrap them in token streams. [`FormatOptions`]
//! configures attribute quoting, self-closing element spacing, file-newline
//! output and the indentation width for genco indent/push tokens in the
//! stream.
//!
//! ```
//! use genco_lang_xml::{Attribute, Element, Text, Tokens};
//!
//! let content: Tokens = Text::tokens("one & two");
//! let output = Element::tokens("item", &[Attribute { name: "id", value: "1" }], &content);
//! assert_eq!(output.to_string()?, "<item id=\"1\">one &amp; two</item>");
//! # Ok::<(), genco::fmt::Error>(())
//! ```

use core::fmt::Write as _;
use genco::{Tokens as GencoTokens, fmt};

mod items;
mod options;
use items::ItemFormat;

/// Short alias for the language configuration passed to Genco.
pub type Config = FormatOptions;

/// XML token stream for standalone documents.
pub type Tokens = GencoTokens<Xml>;

pub use items::*;
pub use options::*;

genco::impl_lang! {
    /// Genco language for standalone XML documents.
    pub Xml {
        type Config = FormatOptions;
        type Format = ();
        type Item = Any;

        fn write_quoted(out: &mut fmt::Formatter<'_>, input: &str) -> fmt::Result {
            for ch in input.chars() {
                match ch {
                    '&' => out.write_str("&amp;")?,
                    '<' => out.write_str("&lt;")?,
                    '>' => out.write_str("&gt;")?,
                    '"' => out.write_str("&quot;")?,
                    '\t' => out.write_str("&#x9;")?,
                    '\n' => out.write_str("&#xA;")?,
                    '\r' => out.write_str("&#xD;")?,
                    _ => out.write_char(ch)?,
                }
            }
            Ok(())
        }
    }

    Text(Text) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Node(Node) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Element(Element) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    EmptyElement(EmptyElement) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }

    Interpolated(Interpolated) {
        fn format(&self, out: &mut fmt::Formatter<'_>, config: &FormatOptions, format: &()) -> fmt::Result {
            self.format_item(out, config, format)
        }
    }
}
