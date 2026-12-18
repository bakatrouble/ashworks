// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (bindings_item, variables_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod bindings_item {
    //! `BindingsItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `bindings` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BindingsItem {
        pub modifiers: String,
        pub constant: bool,
        pub bindings: Vec<OwnedBinding>,
    }

    impl ItemFormat for BindingsItem {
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
                let bindings = this
                    .bindings
                    .iter()
                    .map(|b| Binding {
                        name: &b.name,
                        ty: b.ty.as_deref(),
                        value: b.value.as_ref(),
                    })
                    .collect::<Vec<_>>();
                let bindings = bindings.as_slice();
                let mut result = Tokens::new();
                if !modifiers.is_empty() {
                    result.append(modifiers.to_owned());
                    result.append(" ");
                }
                result.append(if constant { "const " } else { "var " });
                for (index, binding) in bindings.iter().enumerate() {
                    if index != 0 {
                        result.append(config.comma());
                    }
                    result.append(binding.name.to_owned());
                    if let Some(ty) = binding.ty {
                        result.append(if config.insert_space_after_type_colon {
                            ": "
                        } else {
                            ":"
                        });
                        result.append(ty.to_owned());
                    }
                    if let Some(value) = binding.value {
                        result.append(" = ");
                        result.append(value);
                    }
                }
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// One binding in a variable or constant declaration.
    pub struct Binding<'a> {
        /// Trusted AS3 identifier.
        pub name: &'a str,
        /// Trusted AS3 type expression, if present.
        pub ty: Option<&'a str>,
        /// Optional initializer expression.
        pub value: Option<&'a Tokens>,
    }

    /// Owned binding for structured declaration language items.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedBinding {
        pub name: String,
        pub ty: Option<String>,
        pub value: Option<Tokens>,
    }

    impl BindingsItem {
        /// Construct a variable declaration, without the terminating semicolon.
        ///
        /// This form can be used as a `for` header. Provide at least one binding;
        /// modifier and binding names are trusted AS3 source.
        #[must_use]
        pub fn new(modifiers: &str, constant: bool, bindings: &[Binding<'_>]) -> Self {
            BindingsItem {
                modifiers: modifiers.to_owned(),
                constant,
                bindings: bindings
                    .iter()
                    .map(|b| OwnedBinding {
                        name: b.name.to_owned(),
                        ty: b.ty.map(str::to_owned),
                        value: b.value.cloned(),
                    })
                    .collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(modifiers: &str, constant: bool, bindings: &[Binding<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, constant, bindings));
            result
        }
    }
}

pub mod variables_item {
    //! `VariablesItem` language item.

    use super::super::part_c::bindings_item::Binding;
    use crate::items::ItemFormat;
    use crate::{FormatOptions, OwnedBinding, Tokens};
    use genco::fmt;

    /// Structured `variables` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VariablesItem {
        pub modifiers: String,
        pub constant: bool,
        pub declarations: Vec<OwnedBinding>,
    }

    impl ItemFormat for VariablesItem {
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
                let declarations = this
                    .declarations
                    .iter()
                    .map(|b| Binding {
                        name: &b.name,
                        ty: b.ty.as_deref(),
                        value: b.value.as_ref(),
                    })
                    .collect::<Vec<_>>();
                let declarations = declarations.as_slice();
                let mut result = crate::BindingsItem::tokens(modifiers, constant, declarations);
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl VariablesItem {
        /// Construct a terminated variable or constant declaration.
        #[must_use]
        pub fn new(modifiers: &str, constant: bool, declarations: &[Binding<'_>]) -> Self {
            VariablesItem {
                modifiers: modifiers.to_owned(),
                constant,
                declarations: declarations
                    .iter()
                    .map(|b| OwnedBinding {
                        name: b.name.to_owned(),
                        ty: b.ty.map(str::to_owned),
                        value: b.value.cloned(),
                    })
                    .collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(modifiers: &str, constant: bool, declarations: &[Binding<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, constant, declarations));
            result
        }
    }
}
