// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (conditional_block_item, switch_item, try_item) — FLEX-264 S4 shard of
//! `items::statements`; each inline module is one former per-item file.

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

pub mod switch_item {
    //! `SwitchItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A switch statement; callers control fall-through and default uniqueness.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SwitchItem {
        pub value: Tokens,
        pub cases: Vec<OwnedCase>,
    }

    /// An owned switch clause.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedCase {
        pub value: Option<Tokens>,
        pub body: Tokens,
    }

    impl ItemFormat for SwitchItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let mut body = Tokens::new();
                for (index, case) in this.cases.iter().enumerate() {
                    if index != 0 {
                        body.push();
                    }
                    if let Some(value) = &case.value {
                        body.append("case ");
                        body.append(value);
                        body.append(":");
                    } else {
                        body.append("default:");
                    }
                    if config.indent_switch_contents {
                        body.indent();
                        body.append(&case.body);
                        body.unindent();
                    } else if !case.body.is_empty() {
                        body.push();
                        body.append(&case.body);
                    }
                }
                crate::ConditionalBlockItem::tokens("switch", &this.value, &body)
            };
            tokens.format(out, config, format)
        }
    }

    /// One switch clause. `None` represents the default clause; bodies are
    /// emitted verbatim and do not receive an automatic `break`.
    pub struct Case<'a> {
        pub value: Option<&'a Tokens>,
        pub body: &'a Tokens,
    }

    impl SwitchItem {
        /// Construct a switch statement. The caller controls fall-through and ensures
        /// there is at most one default clause.
        #[must_use]
        pub fn new(value: &Tokens, cases: &[Case<'_>]) -> Self {
            SwitchItem {
                value: value.clone(),
                cases: cases
                    .iter()
                    .map(|case| crate::OwnedCase {
                        value: case.value.cloned(),
                        body: case.body.clone(),
                    })
                    .collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(value: &Tokens, cases: &[Case<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(value, cases));
            result
        }
    }
}

pub mod try_item {
    //! `TryItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A try statement. Supply at least one catch or a finally block.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TryItem {
        pub body: Tokens,
        pub catches: Vec<OwnedCatch>,
        pub finally: Option<Tokens>,
    }

    /// An owned catch clause; name and type are trusted AS3 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedCatch {
        pub name: String,
        pub ty: String,
        pub body: Tokens,
    }

    impl ItemFormat for TryItem {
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

            let append_clause_separator = |tokens: &mut Tokens| {
                if config.insert_new_line_else {
                    tokens.push();
                } else {
                    tokens.append(" ");
                }
            };

            let mut tokens = Tokens::new();
            tokens.append("try");
            append_block(&mut tokens, &self.body);
            for catch in &self.catches {
                append_clause_separator(&mut tokens);
                tokens.append("catch");
                tokens.append(config.flow_space());
                tokens.append("(");
                tokens.append(catch.name.clone());
                tokens.append(if config.insert_space_after_type_colon {
                    ": "
                } else {
                    ":"
                });
                tokens.append(catch.ty.clone());
                tokens.append(")");
                append_block(&mut tokens, &catch.body);
            }
            if let Some(body) = &self.finally {
                append_clause_separator(&mut tokens);
                tokens.append("finally");
                append_block(&mut tokens, body);
            }
            tokens.format(out, config, format)
        }
    }

    /// One catch clause; the parameter and type are trusted AS3 source.
    pub struct Catch<'a> {
        pub name: &'a str,
        pub ty: &'a str,
        pub body: &'a Tokens,
    }

    impl TryItem {
        /// Construct a try statement. Supply at least one catch or a finally block.
        #[must_use]
        pub fn new(body: &Tokens, catches: &[Catch<'_>], finally: Option<&Tokens>) -> Self {
            TryItem {
                body: body.clone(),
                catches: catches
                    .iter()
                    .map(|catch| crate::OwnedCatch {
                        name: catch.name.to_owned(),
                        ty: catch.ty.to_owned(),
                        body: catch.body.clone(),
                    })
                    .collect(),
                finally: finally.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(body: &Tokens, catches: &[Catch<'_>], finally: Option<&Tokens>) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(body, catches, finally));
            result
        }
    }
}
