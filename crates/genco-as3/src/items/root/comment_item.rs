//! `CommentItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `line_comment` language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommentItem {
    pub text: String,
}

impl ItemFormat for CommentItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let text = this.text.as_str();
            let mut result = Tokens::new();
            for (index, line) in text.split(['\n', '\r', '\u{2028}', '\u{2029}']).enumerate() {
                if index != 0 {
                    result.push();
                }
                result.append(config.line_comment_prefix());
                result.append(line.to_owned());
            }
            crate::Statement::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

impl CommentItem {
    /// Construct line comments from arbitrary text. Each input line is prefixed
    /// separately, so a newline cannot escape the comment.
    #[must_use]
    pub fn new(text: &str) -> Self {
        CommentItem {
            text: text.to_owned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(text: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(text));
        result
    }
}
