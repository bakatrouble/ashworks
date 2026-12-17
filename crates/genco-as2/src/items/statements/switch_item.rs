//! `SwitchItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A switch statement; callers control fall-through and default uniqueness.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SwitchItem {
    pub value: Tokens,
    pub cases: Vec<OwnedCase>,
}

/// An owned switch clause.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OwnedCase {
    pub value: Option<Tokens>,
    pub body: Tokens,
}

impl ItemFormat for SwitchItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let mut body = Tokens::new();
            for (index, case) in this.cases.iter().enumerate() {
                if index != 0 {
                    body.push();
                }
                if let Some(value) = &case.value {
                    body.append("case ");
                    body.append(value);
                    body.append(":");
                } else {
                    body.append("default:");
                }
                if config.indent_switch_contents {
                    body.indent();
                    body.append(&case.body);
                    body.unindent();
                } else if !case.body.is_empty() {
                    body.push();
                    body.append(&case.body);
                }
            }
            crate::ConditionalBlockItem::tokens("switch", &this.value, &body)
        };
        tokens.format(out, config, format)
    }
}

/// One switch clause. `None` represents the default clause; bodies are
/// emitted verbatim and do not receive an automatic `break`.
pub struct Case<'a> {
    pub value: Option<&'a Tokens>,
    pub body: &'a Tokens,
}

impl SwitchItem {
    /// Construct a switch statement. The caller controls fall-through and ensures
    /// there is at most one default clause.
    #[must_use]
    pub fn new(value: &Tokens, cases: &[Case<'_>]) -> Self {
        SwitchItem {
            value: value.clone(),
            cases: cases
                .iter()
                .map(|case| crate::OwnedCase {
                    value: case.value.cloned(),
                    body: case.body.clone(),
                })
                .collect(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(value: &Tokens, cases: &[Case<'_>]) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(value, cases));
        result
    }
}
