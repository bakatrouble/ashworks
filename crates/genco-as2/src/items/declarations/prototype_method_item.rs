//! `PrototypeMethodItem` language item.

use super::function_assignment_item::FunctionAssignmentItem;
use super::function_item::{OwnedParameter, Parameter};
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
