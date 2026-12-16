//! `DoWhileItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `do_while` statement language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DoWhileItem {
    pub body: Tokens,
    pub condition: Tokens,
}

impl ItemFormat for DoWhileItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("do");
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
        tokens.append(" while");
        tokens.append(config.flow_space());
        tokens.append("(");
        tokens.append(&self.condition);
        tokens.append(")");
        tokens.append(config.semicolon());
        crate::Statement::tokens(tokens).format(out, config, format)
    }
}

impl DoWhileItem {
    /// Construct a `do` / `while` loop.
    #[must_use]
    pub fn new(body: &Tokens, condition: &Tokens) -> Self {
        DoWhileItem {
            body: body.clone(),
            condition: condition.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(body: &Tokens, condition: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(body, condition));
        result
    }
}
