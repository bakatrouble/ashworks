// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (class_item, interface_item, signature_item, metadata_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod class_item {
    //! `ClassItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A class declaration. Names, modifiers and types are trusted AS3 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ClassItem {
        pub modifiers: String,
        pub name: String,
        pub extends: Option<String>,
        pub implements: Vec<String>,
        pub members: Tokens,
    }

    impl ItemFormat for ClassItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut header = String::new();
            if !self.modifiers.is_empty() {
                header.push_str(&self.modifiers);
                header.push(' ');
            }
            header.push_str("class ");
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

    impl ClassItem {
        /// Construct a class, optionally extending a type and implementing interfaces.
        #[must_use]
        pub fn new(
            modifiers: &str,
            name: &str,
            extends: Option<&str>,
            implements: &[&str],
            members: &Tokens,
        ) -> Self {
            ClassItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                extends: extends.map(str::to_owned),
                implements: implements.iter().map(|name| (*name).to_owned()).collect(),
                members: members.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            modifiers: &str,
            name: &str,
            extends: Option<&str>,
            implements: &[&str],
            members: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, extends, implements, members));
            result
        }
    }
}

pub mod interface_item {
    //! `InterfaceItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `interface` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct InterfaceItem {
        pub modifiers: String,
        pub name: String,
        pub extends: Vec<String>,
        pub members: Tokens,
    }

    impl ItemFormat for InterfaceItem {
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
                let extends = this.extends.iter().map(String::as_str).collect::<Vec<_>>();
                let members = &this.members;
                let extends = extends.as_slice();
                let mut header = String::new();
                if !modifiers.is_empty() {
                    header.push_str(modifiers);
                    header.push(' ');
                }
                header.push_str("interface ");
                header.push_str(name);
                if !extends.is_empty() {
                    header.push_str(" extends ");
                    header.push_str(&extends.join(config.comma()));
                }
                crate::Declaration::tokens(crate::BlockItem::tokens(&header, members))
            };
            tokens.format(out, config, format)
        }
    }

    impl InterfaceItem {
        /// Construct an interface, optionally extending other interfaces.
        #[must_use]
        pub fn new(modifiers: &str, name: &str, extends: &[&str], members: &Tokens) -> Self {
            InterfaceItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                extends: extends.iter().map(|s| (*s).to_owned()).collect(),
                members: members.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(modifiers: &str, name: &str, extends: &[&str], members: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, extends, members));
            result
        }
    }
}

pub mod signature_item {
    //! `SignatureItem` language item.

    use super::super::part_d::function_item::{OwnedParameter, Parameter};
    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `signature` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SignatureItem {
        pub modifiers: String,
        pub name: String,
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
            let mut header = String::new();
            if !self.modifiers.is_empty() {
                header.push_str(&self.modifiers);
                header.push(' ');
            }
            header.push_str("function");
            if !self.name.is_empty() || config.insert_space_anonymous_function_keyword {
                header.push(' ');
            }
            header.push_str(&self.name);
            header.push('(');
            for (index, parameter) in self.parameters.iter().enumerate() {
                if index != 0 {
                    header.push_str(config.comma());
                }
                header.push_str(&parameter.name);
                if let Some(ty) = &parameter.ty {
                    header.push_str(if config.insert_space_after_type_colon {
                        ": "
                    } else {
                        ":"
                    });
                    header.push_str(ty);
                }
                if let Some(default) = &parameter.default {
                    header.push_str(" = ");
                    header.push_str(default);
                }
            }
            header.push(')');
            if let Some(ty) = &self.return_type {
                header.push_str(if config.insert_space_after_type_colon {
                    ": "
                } else {
                    ":"
                });
                header.push_str(ty);
            }
            header.push_str(config.semicolon());
            let mut result = Tokens::new();
            result.append(header);
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl SignatureItem {
        /// Construct a bodyless function signature, suitable for an interface.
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

pub mod metadata_item {
    //! `MetadataItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Structured `metadata` declaration language item.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MetadataItem {
        pub name: String,
        pub arguments: Vec<Tokens>,
        pub declaration: Tokens,
    }

    impl ItemFormat for MetadataItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let this = self;
            let tokens: Tokens = {
                let name = this.name.as_str();
                let arguments = this.arguments.as_slice();
                let declaration = &this.declaration;
                let mut result = Tokens::new();
                result.append("[");
                result.append(name.to_owned());
                if !arguments.is_empty() {
                    result.append("(");
                    for (index, argument) in arguments.iter().enumerate() {
                        if index != 0 {
                            result.append(config.comma());
                        }
                        result.append(argument);
                    }
                    result.append(")");
                }
                result.append("]");
                result.push();
                result.append(declaration);
                crate::Declaration::tokens(result)
            };
            tokens.format(out, config, format)
        }
    }

    /// Attach a metadata tag to a declaration. `name` and each argument are
    /// trusted AS3 source; use Genco quoted tokens for string values.
    impl MetadataItem {
        #[must_use]
        pub fn new(name: &str, arguments: &[Tokens], declaration: &Tokens) -> Self {
            MetadataItem {
                name: name.to_owned(),
                arguments: arguments.to_vec(),
                declaration: declaration.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(name: &str, arguments: &[Tokens], declaration: &Tokens) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(name, arguments, declaration));
            result
        }
    }
}
