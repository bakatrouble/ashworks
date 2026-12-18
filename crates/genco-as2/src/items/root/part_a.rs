// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (declaration_item, variable_item, comment_item, block_item, initclip_item, strict_item) — FLEX-264 S4 shard of
//! `items::root`; each inline module is one former per-item file.

pub mod declaration_item {
    //! `Declaration` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A composable declaration represented by its Genco token stream.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Declaration(pub Tokens);

    impl Declaration {
        /// Construct the item around a token stream.
        #[must_use]
        pub fn new(tokens: Tokens) -> Self {
            Declaration(tokens)
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(tokens: Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(tokens));
            result
        }
    }

    impl ItemFormat for Declaration {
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

pub mod variable_item {
    //! `VariableItem` language item.

    use crate::items::ItemFormat;
    use crate::items::declarations::bindings_item::Binding;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A single `var` declaration. AS2 adaptation of the `genco-as3` item:
    /// there is no `const`, so no constant flag is carried.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VariableItem {
        pub modifiers: String,
        pub name: String,
        pub ty: Option<String>,
        pub initializer: Option<Tokens>,
    }

    impl ItemFormat for VariableItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let modifiers = this.modifiers.as_str();
                let name = this.name.as_str();
                let ty = this.ty.as_deref();
                let initializer = this.initializer.as_ref();
                crate::VariablesItem::tokens(
                    modifiers,
                    &[Binding {
                        name,
                        ty,
                        value: initializer,
                    }],
                )
            };
            tokens.format(out, config, format)
        }
    }

    impl VariableItem {
        /// Construct a variable declaration.
        ///
        /// Names, modifiers and types are trusted AS2 source. The initializer,
        /// when present, is a token stream so callers can use
        /// [`genco::tokens::quoted`].
        #[must_use]
        pub fn new(
            modifiers: &str,
            name: &str,
            ty: Option<&str>,
            initializer: Option<&Tokens>,
        ) -> Self {
            VariableItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                ty: ty.map(str::to_owned),
                initializer: initializer.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            modifiers: &str,
            name: &str,
            ty: Option<&str>,
            initializer: Option<&Tokens>,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, ty, initializer));
            result
        }
    }
}

pub mod comment_item {
    //! `CommentItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `line_comment` language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CommentItem {
        pub text: String,
    }

    impl ItemFormat for CommentItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let text = this.text.as_str();
                let mut result = Tokens::new();
                for (index, line) in text.split(['\n', '\r', '\u{2028}', '\u{2029}']).enumerate() {
                    if index != 0 {
                        result.push();
                    }
                    result.append(config.line_comment_prefix());
                    result.append(line.to_owned());
                }
                crate::Statement::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl CommentItem {
        /// Construct line comments from arbitrary text. Each input line is prefixed
        /// separately, so a newline cannot escape the comment.
        #[must_use]
        pub fn new(text: &str) -> Self {
            CommentItem {
                text: text.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(text: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(text));
            result
        }
    }
}

pub mod block_item {
    //! `BlockItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A braced construct with a trusted source header.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BlockItem {
        pub header: String,
        pub body: Tokens,
    }

    impl ItemFormat for BlockItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut tokens = Tokens::new();
            tokens.append(self.header.clone());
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

    impl BlockItem {
        /// Construct a braced declaration or statement around an already-built body.
        ///
        /// `header` is trusted AS2 source, for example `public class Widget` or
        /// `function run():void`. The body is a token stream, not a quoted string.
        #[must_use]
        pub fn new(header: &str, body: &Tokens) -> Self {
            BlockItem {
                header: header.to_owned(),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(header: &str, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(header, body));
            result
        }
    }
}

pub mod initclip_item {
    //! `InitClipItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An AS2 initialization-clip script block:
    ///
    /// ```text
    /// #initclip 500
    /// <body>
    /// #endinitclip
    /// ```
    ///
    /// FFDec wraps `DoInitAction` scripts this way in XFL output, optionally
    /// with a numeric priority on the opening line. The body is indented by
    /// the standard block rule (`insert_spaces`/`tab_size`); AS2 has no
    /// package-indent toggle. Note FFDec's own XFL writer emits the body
    /// flush left, so this item's output differs from FFDec XFL in body
    /// indentation only.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct InitClipItem {
        pub priority: Option<String>,
        pub body: Tokens,
    }

    impl ItemFormat for InitClipItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut result = Tokens::new();
            let header = match &self.priority {
                Some(priority) => format!("#initclip {priority}"),
                None => "#initclip".to_owned(),
            };
            result.append(header);
            result.push();
            result.indent();
            result.append(&self.body);
            result.unindent();
            result.push();
            result.append("#endinitclip");
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl InitClipItem {
        /// Construct an `#initclip` block. `priority` is trusted AS2 source
        /// (typically a decimal integer string) or `None` for a bare directive.
        #[must_use]
        pub fn new(priority: Option<&str>, body: &Tokens) -> Self {
            InitClipItem {
                priority: priority.map(str::to_owned),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(priority: Option<&str>, body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(priority, body));
            result
        }
    }
}

pub mod strict_item {
    //! `StrictItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// The AS2 `#strict` directive line (FFDec `StrictModeActionItem`).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct StrictItem {}

    impl ItemFormat for StrictItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut result = Tokens::new();
            result.append("#strict");
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl Default for StrictItem {
        fn default() -> Self {
            Self::new()
        }
    }

    impl StrictItem {
        /// Construct a `#strict` directive.
        #[must_use]
        pub fn new() -> Self {
            StrictItem {}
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
