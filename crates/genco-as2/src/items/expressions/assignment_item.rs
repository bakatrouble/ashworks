//! `AssignmentItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An assignment expression: `target = value`, `target += value`, and the
/// other compound forms FFDec emits for `SetVariable`/`SetMember`
/// (operators `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`,
/// `>>=`, `>>>=`). The target is emitted ungrouped and must be assignable.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssignmentItem {
    pub target: Tokens,
    pub operator: String,
    pub value: Tokens,
}

impl ItemFormat for AssignmentItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append(&self.target);
        if config.insert_space_binary_operators {
            tokens.append(" ");
        }
        tokens.append(self.operator.clone());
        if config.insert_space_binary_operators {
            tokens.append(" ");
        }
        tokens.append(&self.value);
        tokens.format(out, config, format)
    }
}

impl AssignmentItem {
    /// Construct `<target> <operator> <value>`. `operator` is trusted AS2
    /// source, conventionally `=` or a compound assignment operator.
    #[must_use]
    pub fn new(target: &Tokens, operator: &str, value: &Tokens) -> Self {
        AssignmentItem {
            target: target.clone(),
            operator: operator.to_owned(),
            value: value.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(target: &Tokens, operator: &str, value: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(target, operator, value));
        result
    }
}
