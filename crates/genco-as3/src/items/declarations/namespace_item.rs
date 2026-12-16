//! `NamespaceItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `namespace` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NamespaceItem {
    pub modifiers: String,
    pub name: String,
    pub value: Option<Tokens>,
}

impl ItemFormat for NamespaceItem {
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
            let value = this.value.as_ref();
            let mut header = String::new();
            if !modifiers.is_empty() {
                header.push_str(modifiers);
                header.push(' ');
            }
            header.push_str("namespace ");
            header.push_str(name);
            let mut result = Tokens::new();
            result.append(header);
            if let Some(value) = value {
                result.append(" = ");
                result.append(value);
            }
            result.append(config.semicolon());
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Declare an AS3 namespace. The modifier and name are trusted source.
impl NamespaceItem {
    #[must_use]
    pub fn new(modifiers: &str, name: &str, value: Option<&Tokens>) -> Self {
        NamespaceItem {
            modifiers: modifiers.to_owned(),
            name: name.to_owned(),
            value: value.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(modifiers: &str, name: &str, value: Option<&Tokens>) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(modifiers, name, value));
        result
    }
}
