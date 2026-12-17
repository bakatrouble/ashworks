//! `TellTargetItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A `tellTarget` statement (FFDec `TellTargetActionItem`, a Flash 4-era
/// construct still emitted for AS1/AS2 timelines):
/// `tellTarget (target) { ... }`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TellTargetItem {
    pub target: Tokens,
    pub body: Tokens,
}

impl ItemFormat for TellTargetItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let target = &this.target;
            let body = &this.body;
            crate::ConditionalBlockItem::tokens("tellTarget", target, body)
        };
        tokens.format(out, config, format)
    }
}

impl TellTargetItem {
    /// Construct a `tellTarget` statement. The target is a token stream,
    /// typically a quoted path string or a path expression.
    #[must_use]
    pub fn new(target: &Tokens, body: &Tokens) -> Self {
        TellTargetItem {
            target: target.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(target: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(target, body));
        result
    }
}
