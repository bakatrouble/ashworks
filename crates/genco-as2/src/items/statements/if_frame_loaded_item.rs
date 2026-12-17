//! `IfFrameLoadedItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An `ifFrameLoaded` statement (FFDec `IfFrameLoadedActionItem`):
/// `ifFrameLoaded (frame) { ... }`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IfFrameLoadedItem {
    pub frame: Tokens,
    pub body: Tokens,
}

impl ItemFormat for IfFrameLoadedItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let frame = &this.frame;
            let body = &this.body;
            crate::ConditionalBlockItem::tokens("ifFrameLoaded", frame, body)
        };
        tokens.format(out, config, format)
    }
}

impl IfFrameLoadedItem {
    /// Construct an `ifFrameLoaded` statement. The frame argument is a
    /// token stream, typically a number or a quoted frame label.
    #[must_use]
    pub fn new(frame: &Tokens, body: &Tokens) -> Self {
        IfFrameLoadedItem {
            frame: frame.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(frame: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(frame, body));
        result
    }
}
