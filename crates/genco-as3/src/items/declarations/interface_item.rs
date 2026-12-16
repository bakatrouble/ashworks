//! `InterfaceItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `interface` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InterfaceItem {
    pub modifiers: String,
    pub name: String,
    pub extends: Vec<String>,
    pub members: Tokens,
}

impl ItemFormat for InterfaceItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let modifiers = this.modifiers.as_str();
            let name = this.name.as_str();
            let extends = this.extends.iter().map(String::as_str).collect::<Vec<_>>();
            let members = &this.members;
            let extends = extends.as_slice();
            let mut header = String::new();
            if !modifiers.is_empty() {
                header.push_str(modifiers);
                header.push(' ');
            }
            header.push_str("interface ");
            header.push_str(name);
            if !extends.is_empty() {
                header.push_str(" extends ");
                header.push_str(&extends.join(config.comma()));
            }
            crate::Declaration::tokens(crate::BlockItem::tokens(&header, members))
        };
        tokens.format(out, config, format)
    }
}

impl InterfaceItem {
    /// Construct an interface, optionally extending other interfaces.
    #[must_use]
    pub fn new(modifiers: &str, name: &str, extends: &[&str], members: &Tokens) -> Self {
        InterfaceItem {
            modifiers: modifiers.to_owned(),
            name: name.to_owned(),
            extends: extends.iter().map(|s| (*s).to_owned()).collect(),
            members: members.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(modifiers: &str, name: &str, extends: &[&str], members: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, name, extends, members));
        result
    }
}
