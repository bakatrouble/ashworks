//! `IfItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An if statement and its optional else block.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IfItem {
    pub condition: Tokens,
    pub then_body: Tokens,
    pub else_body: Option<Tokens>,
}

impl ItemFormat for IfItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let append_block = |tokens: &mut Tokens, body: &Tokens| {
            if config.collapse_empty_blocks && body.is_empty() {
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
                tokens.append(body);
                tokens.unindent();
                tokens.append("}");
            }
        };

        let mut tokens = Tokens::new();
        tokens.append("if");
        tokens.append(config.flow_space());
        tokens.append("(");
        tokens.append(&self.condition);
        tokens.append(")");
        append_block(&mut tokens, &self.then_body);
        if let Some(body) = &self.else_body {
            if config.insert_new_line_else {
                tokens.push();
            } else {
                tokens.append(" ");
            }
            tokens.append("else");
            append_block(&mut tokens, body);
        }
        tokens.format(out, config, format)
    }
}

impl IfItem {
    /// Construct an `if` statement with an optional `else` block.
    #[must_use]
    pub fn new(condition: &Tokens, then_body: &Tokens, else_body: Option<&Tokens>) -> Self {
        IfItem {
            condition: condition.clone(),
            then_body: then_body.clone(),
            else_body: else_body.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(condition: &Tokens, then_body: &Tokens, else_body: Option<&Tokens>) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(condition, then_body, else_body));
        result
    }
}
