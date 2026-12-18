// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (function_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod function_item {
    //! `FunctionItem` language item.

    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Whether a [`FunctionItem`] is a plain function or an accessor.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum FunctionKind {
        /// A plain `function` declaration or expression.
        #[default]
        Function,
        /// A getter accessor (`function get name()`).
        Getter,
        /// A setter accessor (`function set name(param)`).
        Setter,
    }

    /// A function declaration or expression and its body.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct FunctionItem {
        pub modifiers: String,
        pub name: String,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
        pub body: Tokens,
        /// Plain function (default) or getter/setter accessor.
        pub kind: FunctionKind,
    }

    impl ItemFormat for FunctionItem {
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
            match self.kind {
                FunctionKind::Function => {
                    header.push_str("function");
                    if !self.name.is_empty() || config.insert_space_anonymous_function_keyword {
                        header.push(' ');
                    }
                }
                // AS3 accessors keep the `function` keyword:
                // `public function get name()` / `function set name(v)`.
                FunctionKind::Getter => header.push_str("function get "),
                FunctionKind::Setter => header.push_str("function set "),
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
            crate::BlockItem::tokens(&header, &self.body).format(out, config, format)
        }
    }

    /// One function parameter. The name, type and optional default are raw AS3.
    #[derive(Debug, Clone, Copy)]
    pub struct Parameter<'a> {
        pub name: &'a str,
        pub ty: Option<&'a str>,
        pub default: Option<&'a str>,
    }

    /// An owned function parameter; fragments are trusted AS3 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedParameter {
        pub name: String,
        pub ty: Option<String>,
        pub default: Option<String>,
    }

    impl FunctionItem {
        /// Construct a function declaration with a braced body.
        ///
        /// `modifiers`, `name`, parameter fragments and `return_type` are trusted AS3
        /// source. Pass an empty modifier string for an unmodified declaration.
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
                kind: FunctionKind::Function,
            }
        }

        /// Construct a getter accessor (`{modifiers} function get {name}(): {ret}`).
        ///
        /// `modifiers`, `name` and `return_type` are trusted AS3 source.
        #[must_use]
        pub fn getter(
            modifiers: &str,
            name: &str,
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Self {
            let mut item = Self::new(modifiers, name, &[], return_type, body);
            item.kind = FunctionKind::Getter;
            item
        }

        /// Construct a getter accessor item and wrap it in a token stream.
        #[must_use]
        pub fn getter_tokens(
            modifiers: &str,
            name: &str,
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::getter(modifiers, name, return_type, body));
            result
        }

        /// Construct a setter accessor (`{modifiers} set {name}({param})`).
        ///
        /// `modifiers`, `name`, the parameter name/type and `return_type`
        /// are trusted AS3 source.
        #[must_use]
        pub fn setter(
            modifiers: &str,
            name: &str,
            parameter: &Parameter<'_>,
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Self {
            let mut item = Self::new(modifiers, name, &[*parameter], return_type, body);
            item.kind = FunctionKind::Setter;
            item
        }

        /// Construct a setter accessor item and wrap it in a token stream.
        #[must_use]
        pub fn setter_tokens(
            modifiers: &str,
            name: &str,
            parameter: &Parameter<'_>,
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::setter(modifiers, name, parameter, return_type, body));
            result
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
