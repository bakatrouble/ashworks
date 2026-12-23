//! Whole-line items: labels, standalone comments, keyword
//! directive lines, AVM2 exception (`try`) ranges, and the
//! AVM1 `ConstantPool` directive.
//!
//! Labels and branch targets are caller-supplied label
//! text (`ofs0145:`, `loc0345:`): naming targets is the
//! consuming utility's job (it owns addresses); this crate
//! only carries the names.

use serde::Serialize;

use crate::FormatOptions;
use crate::items::{ItemFormat, quoted};
use core::fmt::Write as _;
use genco::fmt;

/// A label: full label text including the trailing colon
/// (`ofs0145:`, `loc0345:`), exactly as supplied by the
/// caller.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct LabelItem(pub String);

impl LabelItem {
    /// Construct from the full label text (including any
    /// trailing colon).
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }

    /// The label text.
    #[must_use]
    pub fn render(&self) -> &str {
        &self.0
    }
}

impl ItemFormat for LabelItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// A standalone comment line (`; text`). The text follows
/// the `;` verbatim; callers include any leading space.
/// Used for whole-line comments and for per-instruction
/// hex comment lines in hex-annotated listings (the hex
/// text itself is the caller's composition).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct CommentItem(pub String);

impl CommentItem {
    /// Construct from comment text (without `;`).
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for CommentItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_char(';')?;
        out.write_str(&self.0)
    }
}

/// A keyword directive line: `keyword` alone (`method`,
/// `code`, `}`-style markers composed by callers) or
/// `keyword rest` (`end ; code`, `flag FINAL`,
/// `maxstack 2`). The `rest` is caller-rendered text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct KeywordLine {
    /// Directive keyword.
    pub keyword: String,
    /// Remainder of the line (already rendered), empty for
    /// a bare keyword.
    pub rest: String,
}

impl KeywordLine {
    /// Construct a bare or valued directive line.
    #[must_use]
    pub fn new(keyword: &str, rest: &str) -> Self {
        Self {
            keyword: keyword.to_owned(),
            rest: rest.to_owned(),
        }
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }

    /// Rendered line text.
    #[must_use]
    pub fn render(&self) -> String {
        if self.rest.is_empty() {
            self.keyword.clone()
        } else {
            format!("{} {}", self.keyword, self.rest)
        }
    }
}

impl ItemFormat for KeywordLine {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_str(&self.render())
    }
}

/// An AVM2 exception range line:
/// `try from <from> to <to> target <target> type <ty> name
/// <name> end`. The range endpoints are caller-supplied
/// label names; `ty`/`name` are caller-rendered multiname
/// texts or `null`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct TryItem {
    /// Range start label name.
    pub from: String,
    /// Range end label name.
    pub to: String,
    /// Handler target label name.
    pub target: String,
    /// Exception type text (`null` or multiname text).
    pub ty: String,
    /// Catch variable name text (`null` or multiname text).
    pub name: String,
}

impl TryItem {
    /// Construct a try range from label names and texts.
    #[must_use]
    pub fn new(from: &str, to: &str, target: &str, ty: &str, name: &str) -> Self {
        Self {
            from: from.to_owned(),
            to: to.to_owned(),
            target: target.to_owned(),
            ty: ty.to_owned(),
            name: name.to_owned(),
        }
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }

    /// Rendered line text.
    #[must_use]
    pub fn render(&self) -> String {
        format!(
            "try from {} to {} target {} type {} name {} end",
            self.from, self.to, self.target, self.ty, self.name
        )
    }
}

impl ItemFormat for TryItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        out.write_str(&self.render())
    }
}

/// The AVM1 constant-pool directive line:
/// `ConstantPool "a", "b", …` with each value quoted and
/// pcode-escaped. Callers emit it only when the script
/// uses a constant pool; an empty pool renders the bare
/// keyword.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ConstantPoolItem {
    /// Pool values in pool order (unquoted raw strings).
    pub values: Vec<String>,
}

impl ConstantPoolItem {
    /// Construct from pool values.
    #[must_use]
    pub fn new(values: Vec<String>) -> Self {
        Self { values }
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }

    /// Rendered line text.
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = String::from("ConstantPool");
        for (i, value) in self.values.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push(' ');
            s.push_str(&quoted(value));
        }
        s
    }
}

impl ItemFormat for ConstantPoolItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        _config: &FormatOptions,
        _format: &(),
    ) -> fmt::Result {
        let _ = write!(out, "{}", self.render());
        Ok(())
    }
}
