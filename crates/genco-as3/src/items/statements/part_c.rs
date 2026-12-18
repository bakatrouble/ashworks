// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (do_while_item, break_item, continue_item, labeled_item, with_item, default_xml_namespace_item) — FLEX-264 S4 shard of
//! `items::statements`; each inline module is one former per-item file.

pub mod do_while_item {
    //! `DoWhileItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `do_while` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct DoWhileItem {
        pub body: Tokens,
        pub condition: Tokens,
    }

    impl ItemFormat for DoWhileItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("do");
            if config.collapse_empty_blocks && self.body.is_empty() {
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
                tokens.append(&self.body);
                tokens.unindent();
                tokens.append("}");
            }
            tokens.append(" while");
            tokens.append(config.flow_space());
            tokens.append("(");
            tokens.append(&self.condition);
            tokens.append(")");
            tokens.append(config.semicolon());
            crate::Statement::tokens(tokens).format(out, config, format)
        }
    }

    impl DoWhileItem {
        /// Construct a `do` / `while` loop.
        #[must_use]
        pub fn new(body: &Tokens, condition: &Tokens) -> Self {
            DoWhileItem {
                body: body.clone(),
                condition: condition.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(body: &Tokens, condition: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(body, condition));
            result
        }
    }
}

pub mod break_item {
    //! `BreakItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `break_` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BreakItem {
        pub label: Option<String>,
    }

    impl ItemFormat for BreakItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("break");
            if let Some(label) = &self.label {
                tokens.append(" ");
                tokens.append(label.clone());
            }
            tokens.append(config.semicolon());
            crate::Statement::tokens(tokens).format(out, config, format)
        }
    }

    impl BreakItem {
        /// Construct a `break` statement with an optional trusted label.
        #[must_use]
        pub fn new(label: Option<&str>) -> Self {
            BreakItem {
                label: label.map(str::to_owned),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(label: Option<&str>) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(label));
            result
        }
    }
}

pub mod continue_item {
    //! `ContinueItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `continue_` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ContinueItem {
        pub label: Option<String>,
    }

    impl ItemFormat for ContinueItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append("continue");
            if let Some(label) = &self.label {
                tokens.append(" ");
                tokens.append(label.clone());
            }
            tokens.append(config.semicolon());
            crate::Statement::tokens(tokens).format(out, config, format)
        }
    }

    impl ContinueItem {
        /// Construct a `continue` statement with an optional trusted label.
        #[must_use]
        pub fn new(label: Option<&str>) -> Self {
            ContinueItem {
                label: label.map(str::to_owned),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(label: Option<&str>) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(label));
            result
        }
    }
}

pub mod labeled_item {
    //! `LabeledItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `labeled` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct LabeledItem {
        pub label: String,
        pub statement: Tokens,
    }

    impl ItemFormat for LabeledItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let label = this.label.as_str();
                let statement = &this.statement;
                let mut result = Tokens::new();
                result.append(label.to_owned());
                result.append(": ");
                result.append(statement);
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Attach a trusted label to a statement.
    impl LabeledItem {
        #[must_use]
        pub fn new(label: &str, statement: &Tokens) -> Self {
            LabeledItem {
                label: label.to_owned(),
                statement: statement.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(label: &str, statement: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(label, statement));
            result
        }
    }
}

pub mod with_item {
    //! `WithItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `with_` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct WithItem {
        pub object: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for WithItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let object = &this.object;
                let body = &this.body;
                crate::ConditionalBlockItem::tokens("with", object, body)
            };
            tokens.format(out, config, format)
        }
    }

    impl WithItem {
        /// Construct a `with` statement.
        #[must_use]
        pub fn new(object: &Tokens, body: &Tokens) -> Self {
            WithItem {
                object: object.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(object: &Tokens, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(object, body));
            result
        }
    }
}

pub mod default_xml_namespace_item {
    //! `DefaultXmlNamespaceItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `default_xml_namespace` statement language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct DefaultXmlNamespaceItem {
        pub value: Tokens,
    }

    impl ItemFormat for DefaultXmlNamespaceItem {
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
                result.append("default xml namespace = ");
                result.append(value);
                result.append(config.semicolon());
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl DefaultXmlNamespaceItem {
        /// Construct a default XML namespace directive.
        #[must_use]
        pub fn new(value: &Tokens) -> Self {
            DefaultXmlNamespaceItem {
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
