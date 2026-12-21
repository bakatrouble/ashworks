// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dialect-erased token tree returned by graph target items.
//!
//! Every item prints by producing genco tokens: AS3 items
//! build `genco_lang_as3::Tokens`, AS2 items build
//! `genco_lang_as2::Tokens`, and shared graph items dispatch
//! on the print context (see `GraphTargetItem::tokens`).
//! [`ItemTokens`] erases which dialect a tree belongs to so
//! the object-safe `GraphTargetItem` trait can return it;
//! composition converts a child tree into the parent's
//! dialect (foreign trees render to text and re-enter as a
//! literal, which preserves the source text), and output is
//! formatted once at the end by the owning dialect's genco
//! formatter with its default options.

use genco::tokens::ItemStr;
use genco_lang_as2::Tokens as As2Tokens;
use genco_lang_as3::Tokens as As3Tokens;

/// Dialect choice for a shared graph item: the item's own
/// dialect (`"AVM2"` / `"Action"`) wins, then the print
/// context (AS3 when an AVM2 constant pool is present).
#[must_use]
pub fn shared_is_as3(
    dialect: Option<&(dyn crate::graph::graph_target_dialect::GraphTargetDialect + 'static)>,
    local_data: &crate::graph::model::local_data::LocalData,
) -> bool {
    match dialect.map(crate::graph::graph_target_dialect::GraphTargetDialect::get_name) {
        Some(name) if name == "AVM2" => true,
        Some(name) if name == "Action" => false,
        _ => local_data.is_as3(),
    }
}

impl Default for ItemTokens {
    fn default() -> Self {
        Self::As3(As3Tokens::new())
    }
}

/// Token tree of one graph target item, in either dialect.
#[derive(Debug, Clone)]
pub enum ItemTokens {
    /// AS3 token tree (`genco_lang_as3`).
    As3(As3Tokens),
    /// AS2 token tree (`genco_lang_as2`).
    As2(As2Tokens),
}

impl ItemTokens {
    /// Wraps an AS3 token tree.
    #[must_use]
    pub fn as3(tokens: As3Tokens) -> Self {
        Self::As3(tokens)
    }

    /// Wraps an AS2 token tree.
    #[must_use]
    pub fn as2(tokens: As2Tokens) -> Self {
        Self::As2(tokens)
    }

    /// A single AS3 literal fragment (raw source text).
    #[must_use]
    pub fn literal_as3(text: &str) -> Self {
        let mut tokens = As3Tokens::new();
        if !text.is_empty() {
            tokens.append(ItemStr::from(text));
        }
        Self::As3(tokens)
    }

    /// A single AS2 literal fragment (raw source text).
    #[must_use]
    pub fn literal_as2(text: &str) -> Self {
        let mut tokens = As2Tokens::new();
        if !text.is_empty() {
            tokens.append(ItemStr::from(text));
        }
        Self::As2(tokens)
    }

    /// Whether the tree holds no tokens (or only empty
    /// literals): the item printed nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::As3(tokens) => tokens.is_empty(),
            Self::As2(tokens) => tokens.is_empty(),
        }
    }

    /// Converts the tree to AS3 tokens for splicing into an
    /// AS3 parent. An AS2 tree is rendered to source text
    /// and re-enters as one literal fragment.
    #[must_use]
    pub fn into_as3(self) -> As3Tokens {
        match self {
            Self::As3(tokens) => tokens,
            Self::As2(tokens) => {
                let text = genco_lang_as2::FormatOptions::default()
                    .format(&tokens)
                    .unwrap_or_default();
                let mut out = As3Tokens::new();
                if !text.is_empty() {
                    out.append(ItemStr::from(text));
                }
                out
            }
        }
    }

    /// Converts the tree to tokens of language `L` for
    /// splicing into a generic `quote!` template (see
    /// [`LangTokens`]).
    #[must_use]
    pub fn into_lang<L: LangTokens>(self) -> genco::Tokens<L> {
        L::from_item_tokens(self)
    }

    /// Converts the tree to AS2 tokens for splicing into an
    /// AS2 parent (mirror of [`Self::into_as3`]).
    #[must_use]
    pub fn into_as2(self) -> As2Tokens {
        match self {
            Self::As2(tokens) => tokens,
            Self::As3(tokens) => {
                let text = genco_lang_as3::FormatOptions::default()
                    .format(&tokens)
                    .unwrap_or_default();
                let mut out = As2Tokens::new();
                if !text.is_empty() {
                    out.append(ItemStr::from(text));
                }
                out
            }
        }
    }

    /// Renders the tree as AS3 source with the genco-as3
    /// default options (an AS2 tree renders with its own
    /// formatter; the source text is dialect-correct either
    /// way for the mixed-tree fallback).
    #[must_use]
    pub fn render_as3(&self) -> String {
        match self {
            Self::As3(tokens) => genco_lang_as3::FormatOptions::default()
                .format(tokens)
                .unwrap_or_default(),
            Self::As2(tokens) => genco_lang_as2::FormatOptions::default()
                .format(tokens)
                .unwrap_or_default(),
        }
    }

    /// Renders the tree as AS2 source with the genco-as2
    /// default options (mirror of [`Self::render_as3`]).
    #[must_use]
    pub fn render_as2(&self) -> String {
        match self {
            Self::As2(tokens) => genco_lang_as2::FormatOptions::default()
                .format(tokens)
                .unwrap_or_default(),
            Self::As3(tokens) => genco_lang_as3::FormatOptions::default()
                .format(tokens)
                .unwrap_or_default(),
        }
    }

    /// Empty tree in the given dialect.
    #[must_use]
    pub fn empty(as3: bool) -> Self {
        if as3 {
            Self::As3(As3Tokens::new())
        } else {
            Self::As2(As2Tokens::new())
        }
    }

    /// Whether the rendered text is empty (a tree holding
    /// only layout tokens renders to nothing).
    #[must_use]
    pub fn renders_empty(&self) -> bool {
        match self {
            Self::As3(_) => self.render_as3().is_empty(),
            Self::As2(_) => self.render_as2().is_empty(),
        }
    }
}

/// Runs the matching dialect builder for a shared item
/// (see [`shared_is_as3`]).
#[must_use]
pub fn shared_dispatch(
    as3: bool,
    build_as3: impl FnOnce() -> As3Tokens,
    build_as2: impl FnOnce() -> As2Tokens,
) -> ItemTokens {
    if as3 {
        ItemTokens::As3(build_as3())
    } else {
        ItemTokens::As2(build_as2())
    }
}

/// A genco language that item token trees convert into
/// (implemented for the AS3 and AS2 languages so shared
/// items can build one generic `quote!` template and run
/// it in either dialect).
pub trait LangTokens: genco::lang::Lang<Item: Clone> {
    /// Converts an erased item tree into this language
    /// (foreign trees render to text and re-enter as one
    /// literal, as in [`ItemTokens::into_as3`]).
    fn from_item_tokens(tokens: ItemTokens) -> genco::Tokens<Self>;
}

impl LangTokens for genco_lang_as3::As3 {
    fn from_item_tokens(tokens: ItemTokens) -> genco::Tokens<Self> {
        tokens.into_as3()
    }
}

impl LangTokens for genco_lang_as2::As2 {
    fn from_item_tokens(tokens: ItemTokens) -> genco::Tokens<Self> {
        tokens.into_as2()
    }
}

/// AS3/AS2 quoted string literal (genco `write_quoted`
/// escape spellings, identical in both language crates):
/// control chars as `\u00xx`, U+2028/U+2029 escaped.
#[must_use]
pub fn quoted_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Prefix every line of `text` with `levels` of
/// four-space indent (including the first line).
#[must_use]
pub fn indent_text(text: &str, levels: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    let base = "    ".repeat(levels);
    let mut out = String::with_capacity(text.len() + base.len());
    for (index, part) in text.split_inclusive('\n').enumerate() {
        if index == 0 || !part.starts_with('\n') {
            out.push_str(&base);
        }
        out.push_str(part);
    }
    out
}

/// `{ ... }` block text: `{}` when empty, else
/// `{\n<indented>\n}` (the old genco block rendering).
#[must_use]
pub fn braced_text(body: &str) -> String {
    if body.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n}}", indent_text(body, 1))
    }
}
