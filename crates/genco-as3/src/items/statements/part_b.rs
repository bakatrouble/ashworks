// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (empty_item, standalone_block_item, super_call_item, throw_item, while_item, for_item, for_in_item) — FLEX-264 S4 shard of
//! `items::statements`; each inline module is one former per-item file.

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

pub mod super_call_item {
    //! `SuperCallItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `super_call` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SuperCallItem {
        pub arguments: Vec<Tokens>,
    }

    impl ItemFormat for SuperCallItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let arguments = this.arguments.as_slice();
                let mut callee = Tokens::new();
                callee.append("super");
                crate::Expression::tokens(crate::CallItem::tokens(&callee, arguments))
            };
            tokens.format(out, config, format)
        }
    }

    impl SuperCallItem {
        /// Construct a `super` constructor call statement.
        #[must_use]
        pub fn new(arguments: &[Tokens]) -> Self {
            SuperCallItem {
                arguments: arguments.to_vec(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(arguments: &[Tokens]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(arguments));
            result
        }
    }
}

pub mod throw_item {
    //! `ThrowItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `throw` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ThrowItem {
        pub value: Tokens,
    }

    impl ItemFormat for ThrowItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let value = &this.value;
                let mut result = Tokens::new();
                result.append("throw ");
                result.append(value);
                result.append(config.semicolon());
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl ThrowItem {
        /// Construct a throw statement.
        #[must_use]
        pub fn new(value: &Tokens) -> Self {
            ThrowItem {
                value: value.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(value: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(value));
            result
        }
    }
}

pub mod while_item {
    //! `WhileItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `while_` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct WhileItem {
        pub condition: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for WhileItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let condition = &this.condition;
                let body = &this.body;
                crate::ConditionalBlockItem::tokens("while", condition, body)
            };
            tokens.format(out, config, format)
        }
    }

    impl WhileItem {
        /// Construct a `while` loop.
        #[must_use]
        pub fn new(condition: &Tokens, body: &Tokens) -> Self {
            WhileItem {
                condition: condition.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(condition: &Tokens, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(condition, body));
            result
        }
    }
}

pub mod for_item {
    //! `ForItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `for_` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ForItem {
        pub initial: Tokens,
        pub condition: Tokens,
        pub update: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for ForItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let initial = &this.initial;
                let condition = &this.condition;
                let update = &this.update;
                let body = &this.body;
                let separator = if config.insert_space_for_loop_semicolon {
                    "; "
                } else {
                    ";"
                };
                let mut header = Tokens::new();
                header.append(initial);
                header.append(separator);
                header.append(condition);
                header.append(separator);
                header.append(update);
                crate::ConditionalBlockItem::tokens("for", &header, body)
            };
            tokens.format(out, config, format)
        }
    }

    impl ForItem {
        /// Construct a `for` loop from its three header fragments and body.
        /// The fragments omit the separating semicolons.
        #[must_use]
        pub fn new(initial: &Tokens, condition: &Tokens, update: &Tokens, body: &Tokens) -> Self {
            ForItem {
                initial: initial.clone(),
                condition: condition.clone(),
                update: update.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            initial: &Tokens,
            condition: &Tokens,
            update: &Tokens,
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(initial, condition, update, body));
            result
        }
    }
}

pub mod for_in_item {
    //! `ForInItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `for_in` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ForInItem {
        pub binding: Tokens,
        pub collection: Tokens,
        pub each: bool,
        pub body: Tokens,
    }

    impl ItemFormat for ForInItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let binding = &this.binding;
                let collection = &this.collection;
                let each = this.each;
                let body = &this.body;
                let mut header = Tokens::new();
                header.append(binding);
                header.append(" in ");
                header.append(collection);
                crate::ConditionalBlockItem::tokens(
                    if each { "for each" } else { "for" },
                    &header,
                    body,
                )
            };
            tokens.format(out, config, format)
        }
    }

    impl ForInItem {
        /// Construct a `for in` or `for each in` loop. The binding is trusted source,
        /// for example `var item:Object`, and does not include `in`.
        #[must_use]
        pub fn new(binding: &Tokens, collection: &Tokens, each: bool, body: &Tokens) -> Self {
            ForInItem {
                binding: binding.clone(),
                collection: collection.clone(),
                each,
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(binding: &Tokens, collection: &Tokens, each: bool, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(binding, collection, each, body));
            result
        }
    }
}
