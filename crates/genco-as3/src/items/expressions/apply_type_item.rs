//! `ApplyTypeItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A type application with trusted type source fragments.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApplyTypeItem {
    pub base: Tokens,
    pub types: Vec<String>,
}

impl ItemFormat for ApplyTypeItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let mut result = crate::GroupItem::tokens(&this.base);
            result.append(".<");
            result.append(this.types.join(config.comma()));
            result.append(">");
            result
        };
        tokens.format(out, config, format)
    }
}

impl ApplyTypeItem {
    /// Apply type arguments to an expression, for example `Vector.<String>`.
    /// Each argument is a trusted AS3 type expression.
    #[must_use]
    pub fn new(base: &Tokens, types: &[&str]) -> Self {
        ApplyTypeItem {
            base: base.clone(),
            types: types.iter().map(|ty| (*ty).to_owned()).collect(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(base: &Tokens, types: &[&str]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(base, types));
        result
    }
}
