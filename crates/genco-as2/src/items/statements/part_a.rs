// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (statement_item, if_item, return_item, sequence_item, expression_statement_item, empty_item, standalone_block_item) — FLEX-264 S4 shard of
//! `items::statements`; each inline module is one former per-item file.

pub mod statement_item {
    //! `Statement` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A composable statement represented by its Genco token stream.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Statement(pub Tokens);

    impl Statement {
        /// Construct the item around a token stream.
        #[must_use]
        pub fn new(tokens: Tokens) -> Self {
            Statement(tokens)
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(tokens: Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(tokens));
            result
        }
    }

    impl ItemFormat for Statement {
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

pub mod if_item {
    //! `IfItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An if statement and its optional else block.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IfItem {
        pub condition: Tokens,
        pub then_body: Tokens,
        pub else_body: Option<Tokens>,
    }

    impl ItemFormat for IfItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let append_block = |tokens: &mut Tokens, body: &Tokens| {
                if config.collapse_empty_blocks && body.is_empty() {
                    if config.open_brace_new_line {
                        tokens.push();
                        tokens.append("{}");
                    } else {
                        tokens.append(" {}");
                    }
                } else {
                    if config.open_brace_new_line {
                        tokens.push();
                        tokens.append("{");
                    } else {
                        tokens.append(" {");
                    }
                    tokens.indent();
                    tokens.append(body);
                    tokens.unindent();
                    tokens.append("}");
                }
            };

            let mut tokens = Tokens::new();
            tokens.append("if");
            tokens.append(config.flow_space());
            tokens.append("(");
            tokens.append(&self.condition);
            tokens.append(")");
            append_block(&mut tokens, &self.then_body);
            if let Some(body) = &self.else_body {
                if config.insert_new_line_else {
                    tokens.push();
                } else {
                    tokens.append(" ");
                }
                tokens.append("else");
                append_block(&mut tokens, body);
            }
            tokens.format(out, config, format)
        }
    }

    impl IfItem {
        /// Construct an `if` statement with an optional `else` block.
        #[must_use]
        pub fn new(condition: &Tokens, then_body: &Tokens, else_body: Option<&Tokens>) -> Self {
            IfItem {
                condition: condition.clone(),
                then_body: then_body.clone(),
                else_body: else_body.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            condition: &Tokens,
            then_body: &Tokens,
            else_body: Option<&Tokens>,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(condition, then_body, else_body));
            result
        }
    }
}

pub mod return_item {
    //! `ReturnItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A return statement.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ReturnItem {
        pub value: Option<Tokens>,
    }

    impl ItemFormat for ReturnItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("return");
            if let Some(value) = &self.value {
                tokens.append(" ");
                tokens.append(value);
            }
            tokens.append(config.semicolon());
            tokens.format(out, config, format)
        }
    }

    impl ReturnItem {
        /// Construct a return statement, with or without a value.
        #[must_use]
        pub fn new(value: Option<&Tokens>) -> Self {
            ReturnItem {
                value: value.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(value: Option<&Tokens>) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(value));
            result
        }
    }
}

pub mod sequence_item {
    //! `SequenceItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `sequence` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SequenceItem {
        pub items: Vec<Tokens>,
    }

    impl ItemFormat for SequenceItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let items = this.items.as_slice();
                let mut result = Tokens::new();
                for (index, item) in items.iter().enumerate() {
                    if index != 0 {
                        result.push();
                    }
                    result.append(item);
                }
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Join statements or declarations, each starting on its own line.
    impl SequenceItem {
        #[must_use]
        pub fn new(items: &[Tokens]) -> Self {
            SequenceItem {
                items: items.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(items: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(items));
            result
        }
    }
}

pub mod expression_statement_item {
    //! `ExpressionStatementItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `expression` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ExpressionStatementItem {
        pub expression: Tokens,
    }

    impl ItemFormat for ExpressionStatementItem {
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
                result.append(expression);
                result.append(config.semicolon());
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Turn an expression into an expression statement. Expressions which are
    /// ambiguous at statement start, such as object and function literals, must
    /// be explicitly grouped with [`crate::helpers::group`].
    impl ExpressionStatementItem {
        #[must_use]
        pub fn new(expression: &Tokens) -> Self {
            ExpressionStatementItem {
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

pub mod empty_item {
    //! `EmptyItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `empty` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct EmptyItem {}

    impl ItemFormat for EmptyItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let tokens: Tokens = {
                let mut result = Tokens::new();
                result.append(";");
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl Default for EmptyItem {
        fn default() -> Self {
            Self::new()
        }
    }

    impl EmptyItem {
        /// Construct an empty statement.
        #[must_use]
        pub fn new() -> Self {
            EmptyItem {}
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens() -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new());
            result
        }
    }
}

pub mod standalone_block_item {
    //! `StandaloneBlockItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `block` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct StandaloneBlockItem {
        pub body: Tokens,
    }

    impl ItemFormat for StandaloneBlockItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            if config.collapse_empty_blocks && self.body.is_empty() {
                tokens.append("{}");
            } else {
                tokens.append("{");
                tokens.indent();
                tokens.append(&self.body);
                tokens.unindent();
                tokens.append("}");
            }
            crate::Statement::tokens(tokens).format(out, config, format)
        }
    }

    impl StandaloneBlockItem {
        /// Construct a standalone block statement.
        #[must_use]
        pub fn new(body: &Tokens) -> Self {
            StandaloneBlockItem { body: body.clone() }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(body));
            result
        }
    }
}
