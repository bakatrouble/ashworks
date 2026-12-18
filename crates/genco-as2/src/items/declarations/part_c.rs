// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped item modules (function_assignment_item, prototype_method_item, prototype_class_item) — FLEX-264 S4 shard of
//! `items::declarations`; each inline module is one former per-item file.

pub mod function_assignment_item {
    //! `FunctionAssignmentItem` language item.

    use super::super::part_a::function_item::{FunctionItem, OwnedParameter, Parameter};
    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Assign an anonymous function to a target expression, as in the
    /// constructor line of a dynamic (prototype-style) AS2 class:
    /// `_global.Foo = function (a) { ... };`.
    ///
    /// The body is the function's braced body; `target` is trusted AS2 source.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct FunctionAssignmentItem {
        pub target: String,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
        pub body: Tokens,
    }

    impl ItemFormat for FunctionAssignmentItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let function = FunctionItem {
                modifiers: String::new(),
                name: String::new(),
                getter: false,
                setter: false,
                parameters: self.parameters.clone(),
                return_type: self.return_type.clone(),
                body: self.body.clone(),
            };
            let mut result = Tokens::new();
            result.append(format!("{} = ", self.target));
            result.append(function);
            result.append(config.semicolon());
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl FunctionAssignmentItem {
        /// Construct `<target> = function(<parameters>)[: return_type] { body };`.
        /// `target` is trusted AS2 source, for example `_global.Foo` or
        /// `Foo.prototype.bar` (the latter is what `PrototypeMethodItem` builds).
        #[must_use]
        pub fn new(
            target: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Self {
            FunctionAssignmentItem {
                target: target.to_owned(),
                parameters: parameters
                    .iter()
                    .map(|p| OwnedParameter {
                        name: p.name.to_owned(),
                        ty: p.ty.map(str::to_owned),
                        default: p.default.map(str::to_owned),
                    })
                    .collect(),
                return_type: return_type.map(str::to_owned),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            target: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(target, parameters, return_type, body));
            result
        }
    }
}

pub mod prototype_method_item {
    //! `PrototypeMethodItem` language item.

    use super::super::part_a::function_item::{OwnedParameter, Parameter};
    use super::super::part_c::function_assignment_item::FunctionAssignmentItem;
    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// Assign a method on a prototype-style AS2 class:
    /// `Foo.prototype.bar = function (x) { ... };`.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PrototypeMethodItem {
        pub class_name: String,
        pub method: String,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
        pub body: Tokens,
    }

    impl ItemFormat for PrototypeMethodItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let assignment = FunctionAssignmentItem {
                target: format!("{}.prototype.{}", self.class_name, self.method),
                parameters: self.parameters.clone(),
                return_type: self.return_type.clone(),
                body: self.body.clone(),
            };
            assignment.format_item(out, config, format)
        }
    }

    impl PrototypeMethodItem {
        /// Construct `<class_name>.prototype.<method> = function(...) { body };`.
        /// Both names are trusted AS2 source; `class_name` may be dotted, for
        /// example `_global.com.example.Foo`.
        #[must_use]
        pub fn new(
            class_name: &str,
            method: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Self {
            PrototypeMethodItem {
                class_name: class_name.to_owned(),
                method: method.to_owned(),
                parameters: parameters
                    .iter()
                    .map(|p| OwnedParameter {
                        name: p.name.to_owned(),
                        ty: p.ty.map(str::to_owned),
                        default: p.default.map(str::to_owned),
                    })
                    .collect(),
                return_type: return_type.map(str::to_owned),
                body: body.clone(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        pub fn tokens(
            class_name: &str,
            method: &str,
            parameters: &[Parameter<'_>],
            return_type: Option<&str>,
            body: &Tokens,
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(class_name, method, parameters, return_type, body));
            result
        }
    }

    /// One prototype-style method: an instance method assigned to
    /// `<class>.prototype.<name>` or a static assigned to `<class>.<name>`
    /// (see `PrototypeClassItem`).
    pub struct PrototypeMethod<'a> {
        pub name: &'a str,
        pub parameters: &'a [Parameter<'a>],
        pub return_type: Option<&'a str>,
        pub body: &'a Tokens,
    }

    /// Owned prototype-style method for structured class items.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct OwnedPrototypeMethod {
        pub name: String,
        pub parameters: Vec<OwnedParameter>,
        pub return_type: Option<String>,
        pub body: Tokens,
    }

    impl OwnedPrototypeMethod {
        pub(crate) fn from_borrowed(method: &PrototypeMethod<'_>) -> Self {
            OwnedPrototypeMethod {
                name: method.name.to_owned(),
                parameters: method
                    .parameters
                    .iter()
                    .map(|p| OwnedParameter {
                        name: p.name.to_owned(),
                        ty: p.ty.map(str::to_owned),
                        default: p.default.map(str::to_owned),
                    })
                    .collect(),
                return_type: method.return_type.map(str::to_owned),
                body: method.body.clone(),
            }
        }
    }
}

pub mod prototype_class_item {
    //! `PrototypeClassItem` language item.

    use super::super::part_a::function_item::OwnedParameter;
    use super::super::part_c::function_assignment_item::FunctionAssignmentItem;
    use super::super::part_c::prototype_method_item::{
        OwnedPrototypeMethod, PrototypeMethod, PrototypeMethodItem,
    };
    use crate::items::ItemFormat;
    use crate::{FormatOptions, Tokens};
    use genco::fmt;

    /// A dynamic (prototype-style) AS2 class, the shape FFDec's
    /// `ActionSourceGenerator.generateTraits` compiles AS2 classes to:
    ///
    /// ```text
    /// _global.Foo = function (a) { ... };        // constructor
    /// _global.Foo.prototype = new Bar();         // only when extends is set
    /// _global.Foo.prototype.m = function () {};  // instance methods
    /// _global.Foo.s = function () {};            // statics
    /// ```
    ///
    /// Instance fields are initialized by the constructor body (typically
    /// `this.x = ...` assignments); this item does not emit field declarations.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct PrototypeClassItem {
        pub name: String,
        pub extends: Option<String>,
        pub constructor_parameters: Vec<OwnedParameter>,
        pub constructor_return_type: Option<String>,
        pub constructor_body: Tokens,
        pub methods: Vec<OwnedPrototypeMethod>,
        pub statics: Vec<OwnedPrototypeMethod>,
    }

    impl ItemFormat for PrototypeClassItem {
        fn format_item(
            &self,
            out: &mut fmt::Formatter<'_>,
            config: &FormatOptions,
            format: &(),
        ) -> fmt::Result {
            let mut result = Tokens::new();
            result.append(FunctionAssignmentItem {
                target: self.name.clone(),
                parameters: self.constructor_parameters.clone(),
                return_type: self.constructor_return_type.clone(),
                body: self.constructor_body.clone(),
            });
            if let Some(base) = &self.extends {
                result.push();
                result.append(format!("{}.prototype = new {}()", self.name, base));
                result.append(config.semicolon());
            }
            for method in &self.methods {
                result.push();
                result.append(PrototypeMethodItem {
                    class_name: self.name.clone(),
                    method: method.name.clone(),
                    parameters: method.parameters.clone(),
                    return_type: method.return_type.clone(),
                    body: method.body.clone(),
                });
            }
            for method in &self.statics {
                result.push();
                result.append(FunctionAssignmentItem {
                    target: format!("{}.{}", self.name, method.name),
                    parameters: method.parameters.clone(),
                    return_type: method.return_type.clone(),
                    body: method.body.clone(),
                });
            }
            crate::Declaration::tokens(result).format(out, config, format)
        }
    }

    impl PrototypeClassItem {
        /// Construct a prototype-style class.
        ///
        /// `name` and `extends` are trusted AS2 source; `name` is typically the
        /// `_global`-qualified path FFDec generates, for example `_global.Foo`.
        /// When `extends` is set, the prototype replacement line is emitted
        /// immediately after the constructor assignment and before any method
        /// assignments, so the methods are not wiped by it.
        #[must_use]
        pub fn new(
            name: &str,
            extends: Option<&str>,
            constructor_parameters: &[super::super::part_a::function_item::Parameter<'_>],
            constructor_return_type: Option<&str>,
            constructor_body: &Tokens,
            methods: &[PrototypeMethod<'_>],
            statics: &[PrototypeMethod<'_>],
        ) -> Self {
            PrototypeClassItem {
                name: name.to_owned(),
                extends: extends.map(str::to_owned),
                constructor_parameters: constructor_parameters
                    .iter()
                    .map(|p| OwnedParameter {
                        name: p.name.to_owned(),
                        ty: p.ty.map(str::to_owned),
                        default: p.default.map(str::to_owned),
                    })
                    .collect(),
                constructor_return_type: constructor_return_type.map(str::to_owned),
                constructor_body: constructor_body.clone(),
                methods: methods
                    .iter()
                    .map(OwnedPrototypeMethod::from_borrowed)
                    .collect(),
                statics: statics
                    .iter()
                    .map(OwnedPrototypeMethod::from_borrowed)
                    .collect(),
            }
        }

        /// Construct the item and wrap it in a token stream.
        #[must_use]
        #[allow(
            clippy::too_many_arguments,
            reason = "mirrors the constructor parameter list"
        )]
        pub fn tokens(
            name: &str,
            extends: Option<&str>,
            constructor_parameters: &[super::super::part_a::function_item::Parameter<'_>],
            constructor_return_type: Option<&str>,
            constructor_body: &Tokens,
            methods: &[PrototypeMethod<'_>],
            statics: &[PrototypeMethod<'_>],
        ) -> Tokens {
            let mut result = Tokens::new();
            result.append(Self::new(
                name,
                extends,
                constructor_parameters,
                constructor_return_type,
                constructor_body,
                methods,
                statics,
            ));
            result
        }
    }
}
