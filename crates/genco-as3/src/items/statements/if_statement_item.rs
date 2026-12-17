//! `IfStatementItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A braceless `if` statement with a single-statement body and an
/// optional `else` single statement. Reference templates mix
/// braceless guards (`if (!mainClass) return null;`) with braced
/// blocks ([`crate::IfItem`]); this item reproduces the braceless
/// shape token-for-token (no added brace tokens).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IfStatementItem {
    pub condition: Tokens,
    pub then_statement: Tokens,
    pub else_statement: Option<Tokens>,
}

impl ItemFormat for IfStatementItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let append_statement = |tokens: &mut Tokens, statement: &Tokens| {
            tokens.push();
            tokens.indent();
            tokens.append(statement);
            tokens.unindent();
        };

        let mut tokens = Tokens::new();
        tokens.append("if");
        tokens.append(config.flow_space());
        tokens.append("(");
        tokens.append(&self.condition);
        tokens.append(")");
        append_statement(&mut tokens, &self.then_statement);
        if let Some(statement) = &self.else_statement {
            if config.insert_new_line_else {
                tokens.push();
            } else {
                tokens.append(" ");
            }
            tokens.append("else");
            append_statement(&mut tokens, statement);
        }
        tokens.format(out, config, format)
    }
}

impl IfStatementItem {
    /// Construct a braceless `if` with an optional braceless `else`.
    #[must_use]
    pub fn new(
        condition: &Tokens,
        then_statement: &Tokens,
        else_statement: Option<&Tokens>,
    ) -> Self {
        IfStatementItem {
            condition: condition.clone(),
            then_statement: then_statement.clone(),
            else_statement: else_statement.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        condition: &Tokens,
        then_statement: &Tokens,
        else_statement: Option<&Tokens>,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(condition, then_statement, else_statement));
        result
    }
}
