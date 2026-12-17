//! `DeleteItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A `delete` expression (FFDec `DeleteActionItem`): `delete obj.prop`,
/// `delete obj[key]`, or `delete (expr)` for the whole-expression form.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeleteItem {
    pub object: Tokens,
    pub selector: DeleteSelector,
}

/// What the `delete` operand selects.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeleteSelector {
    /// Delete the whole operand expression: `delete (expr)`.
    Whole,
    /// Delete a named property: `delete obj.prop`.
    Member(String),
    /// Delete a computed property: `delete obj[key]`.
    Index(Tokens),
}

impl ItemFormat for DeleteItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = Tokens::new();
        tokens.append("delete ");
        match &self.selector {
            DeleteSelector::Whole => {
                tokens.append(crate::GroupItem::tokens(&self.object));
            }
            DeleteSelector::Member(name) => {
                tokens.append(crate::GroupItem::tokens(&self.object));
                tokens.append(".");
                tokens.append(name.clone());
            }
            DeleteSelector::Index(key) => {
                tokens.append(crate::GroupItem::tokens(&self.object));
                tokens.append("[");
                tokens.append(key);
                tokens.append("]");
            }
        }
        tokens.format(out, config, format)
    }
}

impl DeleteItem {
    /// Construct `delete obj.<name>`. `name` is trusted AS2 source.
    #[must_use]
    pub fn new_member(object: &Tokens, name: &str) -> Self {
        DeleteItem {
            object: object.clone(),
            selector: DeleteSelector::Member(name.to_owned()),
        }
    }

    /// Construct `delete obj[<key>]`.
    #[must_use]
    pub fn new_index(object: &Tokens, key: &Tokens) -> Self {
        DeleteItem {
            object: object.clone(),
            selector: DeleteSelector::Index(key.clone()),
        }
    }

    /// Construct `delete (<expression>)`.
    #[must_use]
    pub fn new_whole(expression: &Tokens) -> Self {
        DeleteItem {
            object: expression.clone(),
            selector: DeleteSelector::Whole,
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens_member(object: &Tokens, name: &str) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new_member(object, name));
        result
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens_index(object: &Tokens, key: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new_index(object, key));
        result
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens_whole(expression: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new_whole(expression));
        result
    }
}
