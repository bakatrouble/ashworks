//! `FunctionAssignmentItem` language item.

use super::function_item::{FunctionItem, OwnedParameter, Parameter};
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
