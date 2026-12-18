// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (namespace_item, use_namespace_item, include_item, import_directive_item, use_pragma_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod namespace_item {
    //! `NamespaceItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `namespace` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct NamespaceItem {
        pub modifiers: String,
        pub name: String,
        pub value: Option<Tokens>,
    }

    impl ItemFormat for NamespaceItem {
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
                let value = this.value.as_ref();
                let mut header = String::new();
                if !modifiers.is_empty() {
                    header.push_str(modifiers);
                    header.push(' ');
                }
                header.push_str("namespace ");
                header.push_str(name);
                let mut result = Tokens::new();
                result.append(header);
                if let Some(value) = value {
                    result.append(" = ");
                    result.append(value);
                }
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Declare an AS3 namespace. The modifier and name are trusted source.
    impl NamespaceItem {
        #[must_use]
        pub fn new(modifiers: &str, name: &str, value: Option<&Tokens>) -> Self {
            NamespaceItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                value: value.cloned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(modifiers: &str, name: &str, value: Option<&Tokens>) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, value));
            result
        }
    }
}

pub mod use_namespace_item {
    //! `UseNamespaceItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `use_namespace` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct UseNamespaceItem {
        pub name: String,
    }

    impl ItemFormat for UseNamespaceItem {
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
                result.append("use namespace ");
                result.append(name.to_owned());
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Emit a `use namespace` directive for a trusted namespace name.
    impl UseNamespaceItem {
        #[must_use]
        pub fn new(name: &str) -> Self {
            UseNamespaceItem {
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

pub mod include_item {
    //! `IncludeItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `include` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IncludeItem {
        pub path: String,
    }

    impl ItemFormat for IncludeItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let path = this.path.as_str();
                let mut result = Tokens::new();
                result.append("include ");
                result.append(genco::tokens::quoted(path));
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Emit an include directive. The path is quoted and escaped as an AS3 string.
    impl IncludeItem {
        #[must_use]
        pub fn new(path: &str) -> Self {
            IncludeItem {
                path: path.to_owned(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(path: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(path));
            result
        }
    }
}

pub mod import_directive_item {
    //! `ImportDirectiveItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `import` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImportDirectiveItem {
        pub name: String,
        /// Emit the terminating semicolon (subject to the formatter's
        /// semicolon option). Some reference templates emit specific
        /// imports unterminated (ASI-reliant, e.g. `PreLink`'s
        /// `flash.system.Security` and library `flash.events.Event`
        /// lines); `false` reproduces that shape token-for-token.
        pub terminated: bool,
    }

    impl ItemFormat for ImportDirectiveItem {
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
                if this.terminated {
                    result.append(crate::Import(name.to_owned()));
                } else {
                    result.append(format!("import {name}"));
                }
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl ImportDirectiveItem {
        /// Construct an import directive from a trusted qualified name or wildcard.
        #[must_use]
        pub fn new(name: &str) -> Self {
            ImportDirectiveItem {
                name: name.to_owned(),
                terminated: true,
            }
        }

        /// Construct an import directive without a terminating semicolon
        /// (ASI-reliant), for templates that emit specific imports bare.
        #[must_use]
        pub fn new_unterminated(name: &str) -> Self {
            ImportDirectiveItem {
                name: name.to_owned(),
                terminated: false,
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(name));
            result
        }

        /// Construct an unterminated import item and wrap it in a token stream.
        #[must_use]
        pub fn tokens_unterminated(name: &str) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new_unterminated(name));
            result
        }
    }
}

pub mod use_pragma_item {
    //! `UsePragmaItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `use_pragma` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct UsePragmaItem {
        pub items: Tokens,
    }

    impl ItemFormat for UsePragmaItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let items = &this.items;
                let mut result = Tokens::new();
                result.append("use ");
                result.append(items);
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl UsePragmaItem {
        /// Construct a `use` pragma from trusted AS3 source after the keyword.
        #[must_use]
        pub fn new(items: &Tokens) -> Self {
            UsePragmaItem {
                items: items.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(items: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(items));
            result
        }
    }
}
