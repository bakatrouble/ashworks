// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (xml_text_item, type_operator_item, comma_item, regex_item, qualified_index_item, apply_type_item) — FLEX-264 S4 shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod xml_text_item {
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
}

pub mod type_operator_item {
    //! `TypeOperatorItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `type_operator` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TypeOperatorItem {
        pub value: Tokens,
        pub operator: String,
        pub ty: String,
    }

    impl ItemFormat for TypeOperatorItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let value = &this.value;
                let operator = this.operator.as_str();
                let ty = this.ty.as_str();
                let spaced = config.insert_space_binary_operators
                    || operator
                        .chars()
                        .any(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                let mut result = crate::GroupItem::tokens(value);
                if spaced {
                    result.append(" ");
                }
                result.append(operator.to_owned());
                if spaced {
                    result.append(" ");
                }
                result.append(ty.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl TypeOperatorItem {
        /// Construct an AS3 type test or coercion, such as `value as Type`.
        /// `operator` and `ty` are trusted AS3 source.
        #[must_use]
        pub fn new(value: &Tokens, operator: &str, ty: &str) -> Self {
            TypeOperatorItem {
                value: value.clone(),
                operator: operator.to_owned(),
                ty: ty.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(value: &Tokens, operator: &str, ty: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(value, operator, ty));
            result
        }
    }
}

pub mod comma_item {
    //! `CommaItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `comma` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CommaItem {
        pub expressions: Vec<Tokens>,
    }

    impl ItemFormat for CommaItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let expressions = this.expressions.as_slice();
                let mut result = Tokens::new();
                result.append("(");
                for (index, expression) in expressions.iter().enumerate() {
                    if index != 0 {
                        result.append(config.comma());
                    }
                    result.append(expression);
                }
                result.append(")");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl CommaItem {
        /// Construct a parenthesized comma expression.
        #[must_use]
        pub fn new(expressions: &[Tokens]) -> Self {
            CommaItem {
                expressions: expressions.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(expressions: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(expressions));
            result
        }
    }
}

pub mod regex_item {
    //! `RegexItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `regex` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct RegexItem {
        pub pattern: String,
        pub flags: String,
    }

    impl ItemFormat for RegexItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let pattern = this.pattern.as_str();
                let flags = this.flags.as_str();
                let mut result = Tokens::new();
                result.append("/");
                result.append(pattern.to_owned());
                result.append("/");
                result.append(flags.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl RegexItem {
        /// Construct a regular-expression literal. The pattern and flags are trusted
        /// source: the caller must escape delimiters and provide valid flags.
        #[must_use]
        pub fn new(pattern: &str, flags: &str) -> Self {
            RegexItem {
                pattern: pattern.to_owned(),
                flags: flags.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(pattern: &str, flags: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(pattern, flags));
            result
        }
    }
}

pub mod qualified_index_item {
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
}

pub mod apply_type_item {
    //! `ApplyTypeItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A type application with trusted type source fragments.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ApplyTypeItem {
        pub base: Tokens,
        pub types: Vec<String>,
    }

    impl ItemFormat for ApplyTypeItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let mut result = crate::GroupItem::tokens(&this.base);
                result.append(".<");
                result.append(this.types.join(config.comma()));
                result.append(">");
                result
            };
            tokens.format(out, config, format)
        }
    }

    impl ApplyTypeItem {
        /// Apply type arguments to an expression, for example `Vector.<String>`.
        /// Each argument is a trusted AS3 type expression.
        #[must_use]
        pub fn new(base: &Tokens, types: &[&str]) -> Self {
            ApplyTypeItem {
                base: base.clone(),
                types: types.iter().map(|ty| (*ty).to_owned()).collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(base: &Tokens, types: &[&str]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(base, types));
            result
        }
    }
}
