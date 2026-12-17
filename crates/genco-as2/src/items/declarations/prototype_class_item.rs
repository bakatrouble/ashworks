//! `PrototypeClassItem` language item.

use super::function_assignment_item::FunctionAssignmentItem;
use super::function_item::OwnedParameter;
use super::prototype_method_item::{OwnedPrototypeMethod, PrototypeMethod, PrototypeMethodItem};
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
        constructor_parameters: &[super::function_item::Parameter<'_>],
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
        constructor_parameters: &[super::function_item::Parameter<'_>],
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
