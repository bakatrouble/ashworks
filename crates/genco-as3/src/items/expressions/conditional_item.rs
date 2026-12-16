//! `ConditionalItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `conditional` expression language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConditionalItem {
    pub condition: Tokens,
    pub yes: Tokens,
    pub no: Tokens,
}

impl ItemFormat for ConditionalItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let condition = &this.condition;
            let yes = &this.yes;
            let no = &this.no;
            let mut result = crate::GroupItem::tokens(condition);
            result.append(" ? ");
            result.append(crate::GroupItem::tokens(yes));
            result.append(" : ");
            result.append(crate::GroupItem::tokens(no));
            crate::Expression::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl ConditionalItem {
    /// Construct a conditional expression.
    #[must_use]
    pub fn new(condition: &Tokens, yes: &Tokens, no: &Tokens) -> Self {
        ConditionalItem {
            condition: condition.clone(),
            yes: yes.clone(),
            no: no.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(condition: &Tokens, yes: &Tokens, no: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(condition, yes, no));
        result
    }
}
