// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (class_item, interface_item, function_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod class_item {
    //! `ClassItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A class declaration. Names, modifiers and types are trusted AS2 source.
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

pub mod function_item {
    //! `FunctionItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A function declaration or expression and its body.
    ///
    /// AS2 adaptation of the `genco-as3` item: FFDec emits accessor functions
    /// as `function get name()` / `function set name(value)` (its `isGetter` /
    /// `isSetter` flags), so this item carries `getter`/`setter` flags. At most
    /// one is normally set; both set is caller error and renders `get set`.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct FunctionItem {
        pub modifiers: String,
        pub name: String,
        pub getter: bool,
        pub setter: bool,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
        pub body: Tokens,
    }

    impl ItemFormat for FunctionItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let header = function_header(
                config,
                &self.modifiers,
                &self.name,
                self.getter,
                self.setter,
                &self.parameters,
                self.return_type.as_deref(),
            );
            crate::BlockItem::tokens(&header, &self.body).format(out, config, format)
        }
    }

    /// Build the `function ...(...)` header shared by [`FunctionItem`] and
    /// `SignatureItem`. All fragments are trusted AS2 source.
    pub(crate) fn function_header(
        config: &FormatOptions,
        modifiers: &str,
        name: &str,
        getter: bool,
        setter: bool,
        parameters: &[OwnedParameter],
        return_type: Option<&str>,
    ) -> String {
        let mut header = String::new();
        if !modifiers.is_empty() {
            header.push_str(modifiers);
            header.push(' ');
        }
        header.push_str("function");
        if getter {
            header.push_str(" get");
        }
        if setter {
            header.push_str(" set");
        }
        if !name.is_empty() || config.insert_space_anonymous_function_keyword {
            header.push(' ');
        }
        header.push_str(name);
        header.push('(');
        for (index, parameter) in parameters.iter().enumerate() {
            if index != 0 {
                header.push_str(config.comma());
            }
            header.push_str(&parameter.name);
            if let Some(ty) = &parameter.ty {
                header.push_str(config.type_colon());
                header.push_str(ty);
            }
            if let Some(default) = &parameter.default {
                header.push_str(" = ");
                header.push_str(default);
            }
        }
        header.push(')');
        if let Some(ty) = return_type {
            header.push_str(config.type_colon());
            header.push_str(ty);
        }
        header
    }

    /// One function parameter. The name, type and optional default are raw AS2.
    #[derive(Debug, Clone, Copy)]
    pub struct Parameter<'a> {
        pub name: &'a str,
        pub ty: Option<&'a str>,
        pub default: Option<&'a str>,
    }

    /// An owned function parameter; fragments are trusted AS2 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedParameter {
        pub name: String,
        pub ty: Option<String>,
        pub default: Option<String>,
    }

    impl FunctionItem {
        /// Construct a function declaration with a braced body.
        ///
        /// `modifiers`, `name`, parameter fragments and `return_type` are trusted
        /// AS2 source. Pass an empty modifier string for an unmodified
        /// declaration. FFDec emits parameters untyped; types are optional here
        /// because AS2 typed signatures (`function f(a: Number): Void`) exist.
        #[must_use]
        pub fn new(
            modifiers: &str,
            name: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Self {
            FunctionItem {
                modifiers: modifiers.to_owned(),
                name: name.to_owned(),
                getter: false,
                setter: false,
                parameters: parameters
                    .iter()
                    .map(|parameter| OwnedParameter {
                        name: parameter.name.to_owned(),
                        ty: parameter.ty.map(str::to_owned),
                        default: parameter.default.map(str::to_owned),
                    })
                    .collect(),
                return_type: return_type.map(str::to_owned),
                body: body.clone(),
            }
        }

        /// Mark this function as a getter (`function get name()`).
        #[must_use]
        pub fn with_getter(mut self) -> Self {
            self.getter = true;
            self
        }

        /// Mark this function as a setter (`function set name(value)`).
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
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(modifiers, name, parameters, return_type, body));
            result
        }
    }
}
