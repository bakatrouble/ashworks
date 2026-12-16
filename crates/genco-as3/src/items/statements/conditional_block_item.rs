//! `ConditionalBlockItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A braced control-flow construct and its condition.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConditionalBlockItem {
    pub keyword: String,
    pub condition: Tokens,
    pub body: Tokens,
}

impl ItemFormat for ConditionalBlockItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append(self.keyword.clone());
        tokens.append(config.flow_space());
        tokens.append("(");
        tokens.append(&self.condition);
        tokens.append(")");
        if config.collapse_empty_blocks && self.body.is_empty() {
            if config.open_brace_new_line {
                tokens.push();
                tokens.append("{}");
            } else {
                tokens.append(" {}");
            }
        } else {
            if config.open_brace_new_line {
                tokens.push();
                tokens.append("{");
            } else {
                tokens.append(" {");
            }
            tokens.indent();
            tokens.append(&self.body);
            tokens.unindent();
            tokens.append("}");
        }
        tokens.format(out, config, format)
    }
}

impl ConditionalBlockItem {
    #[must_use]
    pub(crate) fn new(keyword: &str, condition: &Tokens, body: &Tokens) -> Self {
        ConditionalBlockItem {
            keyword: keyword.to_owned(),
            condition: condition.clone(),
            body: body.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub(crate) fn tokens(keyword: &str, condition: &Tokens, body: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(keyword, condition, body));
        result
    }
}
