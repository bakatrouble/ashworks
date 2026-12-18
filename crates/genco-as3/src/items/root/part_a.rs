// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (import_item, declaration_item, package_item, variable_item, comment_item) — FLEX-264 S4 shard of
//! `items::root`; each inline module is one former per-item file.

pub mod import_item {
    //! `Import` language item.

    use crate::FormatOptions;
    use crate::items::ItemFormat;
    use core::fmt::Write as _;
    use genco::fmt;

    /// An AS3 import directive. The qualified name is trusted AS3 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Import(pub String);

    impl ItemFormat for Import {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            _format: &(),
        ) -> fmt::Result {
            out.write_str("import ")?;
            out.write_str(&self.0)?;
            out.write_str(config.semicolon())
        }
    }
}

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

pub mod package_item {
    //! `PackageItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Import, ImportDirectiveItem, Tokens};
    use genco::fmt;

    /// Structured `package` language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PackageItem {
        pub name: String,
        pub imports: Vec<String>,
        /// Explicit import directives (including unterminated ones), used
        /// in place of [`Self::imports`] when non-empty.
        pub directives: Vec<ImportDirectiveItem>,
        pub body: Tokens,
    }

    impl ItemFormat for PackageItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let name = this.name.as_str();
                let imports = this.imports.iter().map(String::as_str).collect::<Vec<_>>();
                let body = &this.body;
                let imports = imports.as_slice();
                let mut contents = Tokens::new();
                if this.directives.is_empty() {
                    for import in imports {
                        contents.push();
                        contents.append(Import((*import).to_owned()));
                    }
                    if !imports.is_empty() {
                        contents.push();
                    }
                } else {
                    for directive in &this.directives {
                        contents.push();
                        contents.append(directive.clone());
                    }
                    contents.push();
                }
                contents.append(body);
                let header = if name.is_empty() {
                    "package".to_owned()
                } else {
                    format!("package {name}")
                };
                let mut result = Tokens::new();
                result.append(header);
                if config.collapse_empty_blocks && contents.is_empty() {
                    if config.open_brace_new_line {
                        result.push();
                        result.append("{}");
                    } else {
                        result.append(" {}");
                    }
                } else {
                    if config.open_brace_new_line {
                        result.push();
                        result.append("{");
                    } else {
                        result.append(" {");
                    }
                    if config.indent_package_contents {
                        result.indent();
                        result.append(&contents);
                        result.unindent();
                    } else {
                        result.push();
                        result.append(&contents);
                        result.push();
                    }
                    result.append("}");
                }
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl PackageItem {
        /// Construct a package with imports inside its braces.
        ///
        /// `name` may be empty for the default package. Each import is a qualified
        /// name or wildcard; names and the body must already be valid AS3.
        #[must_use]
        pub fn new(name: &str, imports: &[&str], body: &Tokens) -> Self {
            PackageItem {
                name: name.to_owned(),
                imports: imports.iter().map(|s| (*s).to_owned()).collect(),
                directives: Vec::new(),
                body: body.clone(),
            }
        }

        /// Construct a package from explicit import directives, so
        /// individual imports can be unterminated (ASI-reliant templates).
        #[must_use]
        pub fn with_directives(
            name: &str,
            directives: &[ImportDirectiveItem],
            body: &Tokens,
        ) -> Self {
            PackageItem {
                name: name.to_owned(),
                imports: Vec::new(),
                directives: directives.to_vec(),
                body: body.clone(),
            }
        }

        /// Construct the directives form and wrap it in a token stream.
        #[must_use]
        pub fn tokens_with_directives(
            name: &str,
            directives: &[ImportDirectiveItem],
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::with_directives(name, directives, body));
            result
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(name: &str, imports: &[&str], body: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(name, imports, body));
            result
        }
    }
}

pub mod variable_item {
    //! `VariableItem` language item.

    use crate::items::ItemFormat;
    use crate::items::declarations::bindings_item::Binding;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `variable` language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VariableItem {
        pub modifiers: String,
        pub constant: bool,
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
                let constant = this.constant;
                let name = this.name.as_str();
                let ty = this.ty.as_deref();
                let initializer = this.initializer.as_ref();
                crate::VariablesItem::tokens(
                    modifiers,
                    constant,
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
        /// Construct a variable or constant declaration.
        ///
        /// Names, modifiers and types are trusted AS3 source. The initializer, when
        /// present, is a token stream so callers can use [`genco::tokens::quoted`].
        #[must_use]
        pub fn new(
            modifiers: &str,
            constant: bool,
            name: &str,
            ty: Option<&str>,
            initializer: Option<&Tokens>,
        ) -> Self {
            VariableItem {
                modifiers: modifiers.to_owned(),
                constant,
                name: name.to_owned(),
                ty: ty.map(str::to_owned),
                initializer: initializer.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            modifiers: &str,
            constant: bool,
            name: &str,
            ty: Option<&str>,
            initializer: Option<&Tokens>,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, constant, name, ty, initializer));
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
