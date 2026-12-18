// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (object_item, vector_item, descendants_item, filter_item, qualified_item, attribute_item, computed_attribute_item) — FLEX-264 S4 shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod object_item {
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
}

pub mod vector_item {
    //! `VectorItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `vector` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VectorItem {
        pub ty: String,
        pub elements: Vec<Tokens>,
    }

    impl ItemFormat for VectorItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let ty = this.ty.as_str();
                let elements = this.elements.as_slice();
                let mut result = Tokens::new();
                result.append("new <");
                result.append(ty.to_owned());
                result.append(">");
                result.append(crate::ArrayItem::tokens(elements));
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl VectorItem {
        /// Construct a typed vector literal, e.g. `new <String>["a"]`.
        /// `ty` is a trusted AS3 type expression.
        #[must_use]
        pub fn new(ty: &str, elements: &[Tokens]) -> Self {
            VectorItem {
                ty: ty.to_owned(),
                elements: elements.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(ty: &str, elements: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(ty, elements));
            result
        }
    }
}

pub mod descendants_item {
    //! `DescendantsItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `descendants` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct DescendantsItem {
        pub base: Tokens,
        pub selector: String,
    }

    impl ItemFormat for DescendantsItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let base = &this.base;
                let selector = this.selector.as_str();
                let mut result = crate::GroupItem::tokens(base);
                result.append("..");
                result.append(selector.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl DescendantsItem {
        /// Construct an E4X descendant access. `selector` is trusted AS3 source,
        /// for example `item`, `*`, or `@id`.
        #[must_use]
        pub fn new(base: &Tokens, selector: &str) -> Self {
            DescendantsItem {
                base: base.clone(),
                selector: selector.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(base: &Tokens, selector: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(base, selector));
            result
        }
    }
}

pub mod filter_item {
    //! `FilterItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `filter` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct FilterItem {
        pub base: Tokens,
        pub condition: Tokens,
    }

    impl ItemFormat for FilterItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let base = &this.base;
                let condition = &this.condition;
                let mut result = crate::GroupItem::tokens(base);
                result.append(".(");
                result.append(condition);
                result.append(")");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl FilterItem {
        /// Construct an E4X filter expression, such as `xml.(price > 1)`.
        #[must_use]
        pub fn new(base: &Tokens, condition: &Tokens) -> Self {
            FilterItem {
                base: base.clone(),
                condition: condition.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(base: &Tokens, condition: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(base, condition));
            result
        }
    }
}

pub mod qualified_item {
    //! `QualifiedItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `qualified` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct QualifiedItem {
        pub namespace: String,
        pub name: String,
    }

    impl ItemFormat for QualifiedItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let namespace = this.namespace.as_str();
                let name = this.name.as_str();
                let mut result = Tokens::new();
                result.append(namespace.to_owned());
                result.append("::");
                result.append(name.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl QualifiedItem {
        /// Construct a namespace-qualified identifier or member name.
        /// Both names are trusted AS3 source.
        #[must_use]
        pub fn new(namespace: &str, name: &str) -> Self {
            QualifiedItem {
                namespace: namespace.to_owned(),
                name: name.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(namespace: &str, name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(namespace, name));
            result
        }
    }
}

pub mod attribute_item {
    //! `AttributeItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `attribute` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct AttributeItem {
        pub name: String,
    }

    impl ItemFormat for AttributeItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let name = this.name.as_str();
                let mut result = Tokens::new();
                result.append("@");
                result.append(name.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl AttributeItem {
        /// Construct an E4X attribute selector, e.g. `@id` or `@*`.
        /// The selector is trusted AS3 source.
        #[must_use]
        pub fn new(name: &str) -> Self {
            AttributeItem {
                name: name.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(name));
            result
        }
    }
}

pub mod computed_attribute_item {
    //! `ComputedAttributeItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `computed_attribute` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ComputedAttributeItem {
        pub expression: Tokens,
    }

    impl ItemFormat for ComputedAttributeItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let expression = &this.expression;
                let mut result = Tokens::new();
                result.append("@[");
                result.append(expression);
                result.append("]");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl ComputedAttributeItem {
        /// Construct a computed E4X attribute selector, `@[expression]`.
        #[must_use]
        pub fn new(expression: &Tokens) -> Self {
            ComputedAttributeItem {
                expression: expression.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(expression: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(expression));
            result
        }
    }
}
