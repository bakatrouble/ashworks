//! `VectorItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `vector` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VectorItem {
    pub ty: String,
    pub elements: Vec<Tokens>,
}

impl ItemFormat for VectorItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let ty = this.ty.as_str();
            let elements = this.elements.as_slice();
            let mut result = Tokens::new();
            result.append("new <");
            result.append(ty.to_owned());
            result.append(">");
            result.append(crate::ArrayItem::tokens(elements));
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl VectorItem {
    /// Construct a typed vector literal, e.g. `new <String>["a"]`.
    /// `ty` is a trusted AS3 type expression.
    #[must_use]
    pub fn new(ty: &str, elements: &[Tokens]) -> Self {
        VectorItem {
            ty: ty.to_owned(),
            elements: elements.to_vec(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(ty: &str, elements: &[Tokens]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(ty, elements));
        result
    }
}
