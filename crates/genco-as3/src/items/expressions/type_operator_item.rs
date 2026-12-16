//! `TypeOperatorItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `type_operator` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeOperatorItem {
    pub value: Tokens,
    pub operator: String,
    pub ty: String,
}

impl ItemFormat for TypeOperatorItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let value = &this.value;
            let operator = this.operator.as_str();
            let ty = this.ty.as_str();
            let spaced = config.insert_space_binary_operators
                || operator
                    .chars()
                    .any(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            let mut result = crate::GroupItem::tokens(value);
            if spaced {
                result.append(" ");
            }
            result.append(operator.to_owned());
            if spaced {
                result.append(" ");
            }
            result.append(ty.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl TypeOperatorItem {
    /// Construct an AS3 type test or coercion, such as `value as Type`.
    /// `operator` and `ty` are trusted AS3 source.
    #[must_use]
    pub fn new(value: &Tokens, operator: &str, ty: &str) -> Self {
        TypeOperatorItem {
            value: value.clone(),
            operator: operator.to_owned(),
            ty: ty.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: &Tokens, operator: &str, ty: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value, operator, ty));
        result
    }
}
