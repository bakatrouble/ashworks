// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (break_item, continue_item, labeled_item, with_item, tell_target_item, if_frame_loaded_item, conditional_block_item) — FLEX-264 S4 shard of
//! `items::statements`; each inline module is one former per-item file.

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

pub mod tell_target_item {
    //! `TellTargetItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A `tellTarget` statement (FFDec `TellTargetActionItem`, a Flash 4-era
    /// construct still emitted for AS1/AS2 timelines):
    /// `tellTarget (target) { ... }`.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TellTargetItem {
        pub target: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for TellTargetItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let target = &this.target;
                let body = &this.body;
                crate::ConditionalBlockItem::tokens("tellTarget", target, body)
            };
            tokens.format(out, config, format)
        }
    }

    impl TellTargetItem {
        /// Construct a `tellTarget` statement. The target is a token stream,
        /// typically a quoted path string or a path expression.
        #[must_use]
        pub fn new(target: &Tokens, body: &Tokens) -> Self {
            TellTargetItem {
                target: target.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(target: &Tokens, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(target, body));
            result
        }
    }
}

pub mod if_frame_loaded_item {
    //! `IfFrameLoadedItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An `ifFrameLoaded` statement (FFDec `IfFrameLoadedActionItem`):
    /// `ifFrameLoaded (frame) { ... }`.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IfFrameLoadedItem {
        pub frame: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for IfFrameLoadedItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let frame = &this.frame;
                let body = &this.body;
                crate::ConditionalBlockItem::tokens("ifFrameLoaded", frame, body)
            };
            tokens.format(out, config, format)
        }
    }

    impl IfFrameLoadedItem {
        /// Construct an `ifFrameLoaded` statement. The frame argument is a
        /// token stream, typically a number or a quoted frame label.
        #[must_use]
        pub fn new(frame: &Tokens, body: &Tokens) -> Self {
            IfFrameLoadedItem {
                frame: frame.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(frame: &Tokens, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(frame, body));
            result
        }
    }
}

pub mod conditional_block_item {
    //! `ConditionalBlockItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A braced control-flow construct and its condition.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ConditionalBlockItem {
        pub keyword: String,
        pub condition: Tokens,
        pub body: Tokens,
    }

    impl ItemFormat for ConditionalBlockItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append(self.keyword.clone());
            tokens.append(config.flow_space());
            tokens.append("(");
            tokens.append(&self.condition);
            tokens.append(")");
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
            tokens.format(out, config, format)
        }
    }

    impl ConditionalBlockItem {
        #[must_use]
        pub(crate) fn new(keyword: &str, condition: &Tokens, body: &Tokens) -> Self {
            ConditionalBlockItem {
                keyword: keyword.to_owned(),
                condition: condition.clone(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub(crate) fn tokens(keyword: &str, condition: &Tokens, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(keyword, condition, body));
            result
        }
    }
}
