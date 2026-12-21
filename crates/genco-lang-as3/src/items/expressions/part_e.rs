// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (xml_item) —  shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod xml_item {
    //! `XmlItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An E4X literal; markup must be valid in the surrounding literal.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct XmlItem {
        pub parts: Vec<OwnedXmlPart>,
    }

    /// An owned raw-markup or embedded-expression part of an E4X literal.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum OwnedXmlPart {
        Markup(String),
        Expression(Tokens),
    }

    impl ItemFormat for XmlItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let mut result = Tokens::new();
                for part in &this.parts {
                    match part {
                        OwnedXmlPart::Markup(text) => result.append(text.clone()),
                        OwnedXmlPart::Expression(expression) => {
                            result.append("{");
                            result.append(expression);
                            result.append("}");
                        }
                    }
                }
                result
            };
            tokens.format(out, config, format)
        }
    }

    /// One part of an XML or XMLList literal. Markup is trusted
    /// source; an expression part prints inside `{…}`.
    pub enum XmlPart<'a> {
        Markup(&'a str),
        Expression(&'a Tokens),
    }

    impl XmlItem {
        /// Construct an E4X literal from trusted markup and embedded expressions.
        /// The markup parts must together form a well-formed XML or XMLList literal.
        #[must_use]
        pub fn new(parts: &[XmlPart<'_>]) -> Self {
            XmlItem {
                parts: parts
                    .iter()
                    .map(|part| match part {
                        XmlPart::Markup(text) => crate::OwnedXmlPart::Markup((*text).to_owned()),
                        XmlPart::Expression(expression) => {
                            crate::OwnedXmlPart::Expression((*expression).clone())
                        }
                    })
                    .collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(parts: &[XmlPart<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(parts));
            result
        }
    }
}
