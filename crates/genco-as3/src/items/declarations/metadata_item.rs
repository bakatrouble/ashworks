//! `MetadataItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// Structured `metadata` declaration language item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MetadataItem {
    pub name: String,
    pub arguments: Vec<Tokens>,
    pub declaration: Tokens,
}

impl ItemFormat for MetadataItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let this = self;
        let tokens: Tokens = {
            let name = this.name.as_str();
            let arguments = this.arguments.as_slice();
            let declaration = &this.declaration;
            let mut result = Tokens::new();
            result.append("[");
            result.append(name.to_owned());
            if !arguments.is_empty() {
                result.append("(");
                for (index, argument) in arguments.iter().enumerate() {
                    if index != 0 {
                        result.append(config.comma());
                    }
                    result.append(argument);
                }
                result.append(")");
            }
            result.append("]");
            result.push();
            result.append(declaration);
            crate::Declaration::tokens(result)
        };
        tokens.format(out, config, format)
    }
}

/// Attach a metadata tag to a declaration. `name` and each argument are
/// trusted AS3 source; use Genco quoted tokens for string values.
impl MetadataItem {
    #[must_use]
    pub fn new(name: &str, arguments: &[Tokens], declaration: &Tokens) -> Self {
        MetadataItem {
            name: name.to_owned(),
            arguments: arguments.to_vec(),
            declaration: declaration.clone(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(name: &str, arguments: &[Tokens], declaration: &Tokens) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(name, arguments, declaration));
        result
    }
}
