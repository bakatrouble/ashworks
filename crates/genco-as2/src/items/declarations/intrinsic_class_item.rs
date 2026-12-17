//! `IntrinsicClassItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// An AS2 intrinsic class declaration: a bodyless class header whose
/// members are signatures and variable declarations, as in Flash's
/// intrinsic libraries:
///
/// ```text
/// intrinsic class Foo extends Bar {
///     static function f(a: Number): Void;
/// }
/// ```
///
/// `class_name` (the class name) and the member tokens are trusted AS2
/// source. Members are typically `SignatureItem` and `VariablesItem`
/// tokens; this item does not validate that they are bodyless.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IntrinsicClassItem {
    pub dynamic: bool,
    pub name: String,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub members: Tokens,
}

impl ItemFormat for IntrinsicClassItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut header = String::new();
        if self.dynamic {
            header.push_str("dynamic ");
        }
        header.push_str("intrinsic class ");
        header.push_str(&self.name);
        if let Some(base) = &self.extends {
            header.push_str(" extends ");
            header.push_str(base);
        }
        if !self.implements.is_empty() {
            header.push_str(" implements ");
            header.push_str(&self.implements.join(config.comma()));
        }
        crate::BlockItem::tokens(&header, &self.members).format(out, config, format)
    }
}

impl IntrinsicClassItem {
    /// Construct an intrinsic class declaration.
    #[must_use]
    pub fn new(
        dynamic: bool,
        name: &str,
        extends: Option<&str>,
        implements: &[&str],
        members: &Tokens,
    ) -> Self {
        IntrinsicClassItem {
            dynamic,
            name: name.to_owned(),
            extends: extends.map(str::to_owned),
            implements: implements.iter().map(|name| (*name).to_owned()).collect(),
            members: members.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        dynamic: bool,
        name: &str,
        extends: Option<&str>,
        implements: &[&str],
        members: &Tokens,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(dynamic, name, extends, implements, members));
        result
    }
}
