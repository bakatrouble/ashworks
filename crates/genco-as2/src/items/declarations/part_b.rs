// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (signature_item, bindings_item, variables_item, intrinsic_class_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod signature_item {
    //! `SignatureItem` language item.

    use super::super::part_a::function_item::{OwnedParameter, Parameter, function_header};
    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `signature` declaration language item: a bodyless function
    /// signature terminated by the configured semicolon, as used inside AS2
    /// interfaces and intrinsic classes.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SignatureItem {
        pub modifiers: String,
        pub name: String,
        pub getter: bool,
        pub setter: bool,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
    }

    impl ItemFormat for SignatureItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut header = function_header(
                config,
                &self.modifiers,
                &self.name,
                self.getter,
                self.setter,
                &self.parameters,
                self.return_type.as_deref(),
            );
            header.push_str(config.semicolon());
            let mut result = Tokens::new();
            result.append(header);
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl SignatureItem {
        /// Construct a bodyless function signature, suitable for an interface
        /// or an intrinsic class.
        #[must_use]
        pub fn new(
            modifiers: &str,
            name: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
        ) -> Self {
            SignatureItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                getter: false,
                setter: false,
                parameters: parameters
                    .iter()
                    .map(|p| OwnedParameter {
                        name: p.name.to_owned(),
                        ty: p.ty.map(str::to_owned),
                        default: p.default.map(str::to_owned),
                    })
                    .collect(),
                return_type: return_type.map(str::to_owned),
            }
        }

        /// Mark this signature as a getter (`function get name()`).
        #[must_use]
        pub fn with_getter(mut self) -> Self {
            self.getter = true;
            self
        }

        /// Mark this signature as a setter (`function set name(value)`).
        #[must_use]
        pub fn with_setter(mut self) -> Self {
            self.setter = true;
            self
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            modifiers: &str,
            name: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, parameters, return_type));
            result
        }
    }
}

pub mod bindings_item {
    //! `BindingsItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `bindings` declaration language item. AS2 adaptation of the
    /// `genco-as3` item: there is no `const`, so no constant flag is carried.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BindingsItem {
        pub modifiers: String,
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
                result.append("var ");
                for (index, binding) in bindings.iter().enumerate() {
                    if index != 0 {
                        result.append(config.comma());
                    }
                    result.append(binding.name.to_owned());
                    if let Some(ty) = binding.ty {
                        result.append(config.type_colon());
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

    /// One binding in a variable declaration.
    pub struct Binding<'a> {
        /// Trusted AS2 identifier.
        pub name: &'a str,
        /// Trusted AS2 type expression, if present.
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
        /// modifier and binding names are trusted AS2 source.
        #[must_use]
        pub fn new(modifiers: &str, bindings: &[Binding<'_>]) -> Self {
            BindingsItem {
                modifiers: modifiers.to_owned(),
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
        pub fn tokens(modifiers: &str, bindings: &[Binding<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, bindings));
            result
        }
    }
}

pub mod variables_item {
    //! `VariablesItem` language item.

    use super::super::part_b::bindings_item::Binding;
    use crate::items::ItemFormat;
    use crate::{FormatOptions, OwnedBinding, Tokens};
    use genco::fmt;

    /// Structured `variables` declaration language item: a `var` declaration
    /// terminated by the configured semicolon.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VariablesItem {
        pub modifiers: String,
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
                let mut result = crate::BindingsItem::tokens(modifiers, declarations);
                result.append(config.semicolon());
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    impl VariablesItem {
        /// Construct a terminated variable declaration.
        #[must_use]
        pub fn new(modifiers: &str, declarations: &[Binding<'_>]) -> Self {
            VariablesItem {
                modifiers: modifiers.to_owned(),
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
        pub fn tokens(modifiers: &str, declarations: &[Binding<'_>]) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, declarations));
            result
        }
    }
}

pub mod intrinsic_class_item {
    //! `IntrinsicClassItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// An AS2 intrinsic class declaration: a bodyless class header whose
    /// members are signatures and variable declarations, as in Flash's
    /// intrinsic libraries:
    ///
    /// ```text
    /// intrinsic class Foo extends Bar {
    ///     static function f(a: Number): Void;
    /// }
    /// ```
    ///
    /// `class_name` (the class name) and the member tokens are trusted AS2
    /// source. Members are typically `SignatureItem` and `VariablesItem`
    /// tokens; this item does not validate that they are bodyless.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct IntrinsicClassItem {
        pub dynamic: bool,
        pub name: String,
        pub extends: Option<String>,
        pub implements: Vec<String>,
        pub members: Tokens,
    }

    impl ItemFormat for IntrinsicClassItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut header = String::new();
            if self.dynamic {
                header.push_str("dynamic ");
            }
            header.push_str("intrinsic class ");
            header.push_str(&self.name);
            if let Some(base) = &self.extends {
                header.push_str(" extends ");
                header.push_str(base);
            }
            if !self.implements.is_empty() {
                header.push_str(" implements ");
                header.push_str(&self.implements.join(config.comma()));
            }
            crate::BlockItem::tokens(&header, &self.members).format(out, config, format)
        }
    }

    impl IntrinsicClassItem {
        /// Construct an intrinsic class declaration.
        #[must_use]
        pub fn new(
            dynamic: bool,
            name: &str,
            extends: Option<&str>,
            implements: &[&str],
            members: &Tokens,
        ) -> Self {
            IntrinsicClassItem {
                dynamic,
                name: name.to_owned(),
                extends: extends.map(str::to_owned),
                implements: implements.iter().map(|name| (*name).to_owned()).collect(),
                members: members.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            dynamic: bool,
            name: &str,
            extends: Option<&str>,
            implements: &[&str],
            members: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(dynamic, name, extends, implements, members));
            result
        }
    }
}
