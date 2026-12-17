//! `ClassItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A class declaration. Names, modifiers and types are trusted AS2 source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClassItem {
    pub modifiers: String,
    pub name: String,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub members: Tokens,
}

impl ItemFormat for ClassItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut header = String::new();
        if !self.modifiers.is_empty() {
            header.push_str(&self.modifiers);
            header.push(' ');
        }
        header.push_str("class ");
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

impl ClassItem {
    /// Construct a class, optionally extending a type and implementing interfaces.
    #[must_use]
    pub fn new(
        modifiers: &str,
        name: &str,
        extends: Option<&str>,
        implements: &[&str],
        members: &Tokens,
    ) -> Self {
        ClassItem {
            modifiers: modifiers.to_owned(),
            name: name.to_owned(),
            extends: extends.map(str::to_owned),
            implements: implements.iter().map(|name| (*name).to_owned()).collect(),
            members: members.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(
        modifiers: &str,
        name: &str,
        extends: Option<&str>,
        implements: &[&str],
        members: &Tokens,
    ) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, name, extends, implements, members));
        result
    }
}
