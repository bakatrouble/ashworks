// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (new_item, new_expression_item, member_item, index_item, conditional_item, object_item) — FLEX-264 S4 shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod new_item {
    //! `NewItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `new_` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct NewItem {
        pub constructor: String,
        pub arguments: Vec<Tokens>,
    }

    impl ItemFormat for NewItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let constructor = this.constructor.as_str();
                let arguments = this.arguments.as_slice();
                let mut callee = Tokens::new();
                callee.append(constructor.to_owned());
                let mut result = Tokens::new();
                result.append("new ");
                result.append(crate::CallItem::tokens(&callee, arguments));
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl NewItem {
        /// Construct a `new` expression. `constructor` is trusted AS2 source, for
        /// example `Widget` or `Widget`.
        #[must_use]
        pub fn new(constructor: &str, arguments: &[Tokens]) -> Self {
            NewItem {
                constructor: constructor.to_owned(),
                arguments: arguments.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(constructor: &str, arguments: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(constructor, arguments));
            result
        }
    }
}

pub mod new_expression_item {
    //! `NewExpressionItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `new_expression` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct NewExpressionItem {
        pub constructor: Tokens,
        pub arguments: Vec<Tokens>,
    }

    impl ItemFormat for NewExpressionItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let constructor = &this.constructor;
                let arguments = this.arguments.as_slice();
                let mut result = Tokens::new();
                result.append("new ");
                result.append(crate::CallItem::tokens(constructor, arguments));
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl NewExpressionItem {
        /// Construct a `new` expression from a constructor token stream.
        /// The constructor must already be grouped when its syntax requires it.
        #[must_use]
        pub fn new(constructor: &Tokens, arguments: &[Tokens]) -> Self {
            NewExpressionItem {
                constructor: constructor.clone(),
                arguments: arguments.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(constructor: &Tokens, arguments: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(constructor, arguments));
            result
        }
    }
}

pub mod member_item {
    //! `MemberItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `member` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MemberItem {
        pub object: Tokens,
        pub name: String,
    }

    impl ItemFormat for MemberItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let object = &this.object;
                let name = this.name.as_str();
                let mut result = crate::GroupItem::tokens(object);
                result.append(".");
                result.append(name.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl MemberItem {
        /// Construct a property access. `name` is trusted AS2 source.
        #[must_use]
        pub fn new(object: &Tokens, name: &str) -> Self {
            MemberItem {
                object: object.clone(),
                name: name.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(object: &Tokens, name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(object, name));
            result
        }
    }
}

pub mod index_item {
    //! `IndexItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `index` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IndexItem {
        pub object: Tokens,
        pub key: Tokens,
    }

    impl ItemFormat for IndexItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let object = &this.object;
                let key = &this.key;
                let mut result = crate::GroupItem::tokens(object);
                result.append("[");
                result.append(key);
                result.append("]");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl IndexItem {
        /// Construct an indexed property access.
        #[must_use]
        pub fn new(object: &Tokens, key: &Tokens) -> Self {
            IndexItem {
                object: object.clone(),
                key: key.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(object: &Tokens, key: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(object, key));
            result
        }
    }
}

pub mod conditional_item {
    //! `ConditionalItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `conditional` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ConditionalItem {
        pub condition: Tokens,
        pub yes: Tokens,
        pub no: Tokens,
    }

    impl ItemFormat for ConditionalItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let condition = &this.condition;
                let yes = &this.yes;
                let no = &this.no;
                let mut result = crate::GroupItem::tokens(condition);
                result.append(" ? ");
                result.append(crate::GroupItem::tokens(yes));
                result.append(" : ");
                result.append(crate::GroupItem::tokens(no));
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl ConditionalItem {
        /// Construct a conditional expression.
        #[must_use]
        pub fn new(condition: &Tokens, yes: &Tokens, no: &Tokens) -> Self {
            ConditionalItem {
                condition: condition.clone(),
                yes: yes.clone(),
                no: no.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(condition: &Tokens, yes: &Tokens, no: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(condition, yes, no));
            result
        }
    }
}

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
