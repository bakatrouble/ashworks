//! `MemberSelectorItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `member_selector` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemberSelectorItem {
    pub object: Tokens,
    pub selector: Tokens,
}

impl ItemFormat for MemberSelectorItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let object = &this.object;
            let selector = &this.selector;
            let mut result = crate::GroupItem::tokens(object);
            result.append(".");
            result.append(selector);
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl MemberSelectorItem {
    /// Construct a member access using a tokenized selector, such as a
    /// namespace-qualified or E4X attribute selector.
    #[must_use]
    pub fn new(object: &Tokens, selector: &Tokens) -> Self {
        MemberSelectorItem {
            object: object.clone(),
            selector: selector.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(object: &Tokens, selector: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(object, selector));
        result
    }
}
