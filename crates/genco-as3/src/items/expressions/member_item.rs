//! `MemberItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `member` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemberItem {
    pub object: Tokens,
    pub name: String,
}

impl ItemFormat for MemberItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let object = &this.object;
            let name = this.name.as_str();
            let mut result = crate::GroupItem::tokens(object);
            result.append(".");
            result.append(name.to_owned());
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl MemberItem {
    /// Construct a property access. `name` is trusted AS3 source.
    #[must_use]
    pub fn new(object: &Tokens, name: &str) -> Self {
        MemberItem {
            object: object.clone(),
            name: name.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(object: &Tokens, name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(object, name));
        result
    }
}
