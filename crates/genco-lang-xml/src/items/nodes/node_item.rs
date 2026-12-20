//! `Node` XML language item and XML part description.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::{Tokens as GencoTokens, fmt, lang::Lang};

/// A standalone XML node represented by its Genco token stream.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Node(pub Tokens);

impl ItemFormat for Node {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        self.0.format(out, config, format)
    }
}

/// A raw markup fragment or a language expression embedded in braces.
/// Embeddings are useful for host languages such as AS3 E4X, but are not
/// themselves ordinary XML.
pub enum Part<'a, L: Lang> {
    Markup(&'a str),
    Expression(&'a GencoTokens<L>),
}
