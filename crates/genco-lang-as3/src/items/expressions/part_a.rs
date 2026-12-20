// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (expression_item, binary_item, call_item, array_item, group_item, prefix_item, postfix_item) —  shard of
//! `items::expressions`; each inline module is one former per-item file.

pub mod expression_item {
    //! `Expression` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A composable expression represented by its Genco token stream.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Expression(pub Tokens);

    impl Expression {
        /// Construct the item around a token stream.
        #[must_use]
        pub fn new(tokens: Tokens) -> Self {
            Expression(tokens)
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(tokens: Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(tokens));
            result
        }
    }

    impl ItemFormat for Expression {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            self.0.format(out, config, format)
        }
    }
}

pub mod binary_item {
    //! `BinaryItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A binary expression. The operator is trusted AS3 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BinaryItem {
        pub left: Tokens,
        pub operator: String,
        pub right: Tokens,
    }

    impl ItemFormat for BinaryItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let spaced = config.insert_space_binary_operators
                || self
                    .operator
                    .chars()
                    .any(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            let mut tokens = Tokens::new();
            tokens.append(crate::GroupItem::tokens(&self.left));
            if spaced {
                tokens.append(" ");
            }
            tokens.append(self.operator.clone());
            if spaced {
                tokens.append(" ");
            }
            tokens.append(crate::GroupItem::tokens(&self.right));
            tokens.format(out, config, format)
        }
    }

    impl BinaryItem {
        /// Construct a binary expression. `operator` is trusted AS3 source.
        #[must_use]
        pub fn new(left: &Tokens, operator: &str, right: &Tokens) -> Self {
            BinaryItem {
                left: left.clone(),
                operator: operator.to_owned(),
                right: right.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(left: &Tokens, operator: &str, right: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(left, operator, right));
            result
        }
    }
}

pub mod call_item {
    //! `CallItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A call expression with separately formatted arguments.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CallItem {
        pub callee: Tokens,
        pub arguments: Vec<Tokens>,
    }

    impl ItemFormat for CallItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append(&self.callee);
            tokens.append("(");
            for (index, argument) in self.arguments.iter().enumerate() {
                if index != 0 {
                    tokens.append(config.comma());
                }
                tokens.append(argument);
            }
            tokens.append(")");
            tokens.format(out, config, format)
        }
    }

    impl CallItem {
        /// Construct a call expression from a callee and argument token streams.
        /// Group a compound callee explicitly with [`crate::helpers::group`].
        #[must_use]
        pub fn new(callee: &Tokens, arguments: &[Tokens]) -> Self {
            CallItem {
                callee: callee.clone(),
                arguments: arguments.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(callee: &Tokens, arguments: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(callee, arguments));
            result
        }
    }
}

pub mod array_item {
    //! `ArrayItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An array literal.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ArrayItem {
        pub elements: Vec<Tokens>,
    }

    impl ItemFormat for ArrayItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("[");
            for (index, element) in self.elements.iter().enumerate() {
                if index != 0 {
                    tokens.append(config.comma());
                }
                tokens.append(element);
            }
            tokens.append("]");
            tokens.format(out, config, format)
        }
    }

    impl ArrayItem {
        /// Construct an array literal.
        #[must_use]
        pub fn new(elements: &[Tokens]) -> Self {
            ArrayItem {
                elements: elements.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(elements: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(elements));
            result
        }
    }
}

pub mod group_item {
    //! `GroupItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `group` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct GroupItem {
        pub expression: Tokens,
    }

    impl ItemFormat for GroupItem {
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
                result.append("(");
                result.append(expression);
                result.append(")");
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl GroupItem {
        /// Group an expression explicitly.
        #[must_use]
        pub fn new(expression: &Tokens) -> Self {
            GroupItem {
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

pub mod prefix_item {
    //! `PrefixItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `prefix` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PrefixItem {
        pub operator: String,
        pub operand: Tokens,
    }

    impl ItemFormat for PrefixItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let operator = this.operator.as_str();
                let operand = &this.operand;
                let mut result = Tokens::new();
                result.append(operator.to_owned());
                // Word operators keep their required separator
                // (`typeof (x)`); symbol operators bind directly
                // to the grouped operand (`!(x)`).
                if matches!(operator, "typeof" | "delete" | "void" | "++" | "--") {
                    result.append(" ");
                }
                if matches!(operator, "++" | "--") {
                    result.append(operand);
                } else {
                    result.append(crate::GroupItem::tokens(operand));
                }
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl PrefixItem {
        /// Construct a prefix expression such as `!value` or `typeof value`.
        /// Increment and decrement operands are emitted without grouping and must be
        /// valid assignable AS3 expressions.
        #[must_use]
        pub fn new(operator: &str, operand: &Tokens) -> Self {
            PrefixItem {
                operator: operator.to_owned(),
                operand: operand.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(operator: &str, operand: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(operator, operand));
            result
        }
    }
}

pub mod postfix_item {
    //! `PostfixItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `postfix` expression language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PostfixItem {
        pub operand: Tokens,
        pub operator: String,
    }

    impl ItemFormat for PostfixItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let operand = &this.operand;
                let operator = this.operator.as_str();
                let mut result = Tokens::new();
                result.append(operand);
                result.append(operator.to_owned());
                crate::Expression::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl PostfixItem {
        /// Construct a postfix expression such as `value++`. The operator and
        /// operand must form a valid assignable AS3 expression; group a compound
        /// operand explicitly when needed.
        #[must_use]
        pub fn new(operand: &Tokens, operator: &str) -> Self {
            PostfixItem {
                operand: operand.clone(),
                operator: operator.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(operand: &Tokens, operator: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(operand, operator));
            result
        }
    }
}
