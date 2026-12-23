//! Composite listing items: a flat block of lines, a
//! braced container block (AVM1 function/try bodies), and
//! a whole AVM2 method listing (`method`/`body`/`code`
//! framing around header items, code lines and exception
//! ranges).
//!
//! Single render path: composites never re-render their
//! children's text. [`Line::format_into`] appends the
//! child item itself into the output token stream, so
//! each item shape has exactly one `format_item` impl and
//! formatter indentation state flows through composites
//! unchanged.

use serde::Serialize;

use crate::FormatOptions;
use crate::items::{
    BodyHeaderItem, CommentItem, ConstantPoolItem, InstructionItem, ItemFormat, KeywordLine,
    LabelItem, MethodHeaderItem, TraitHeaderItem, TryItem,
};
use genco::fmt;

/// One line (or block) inside a [`ListingItem`],
/// [`BlockItem`] or [`MethodListingItem`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Line {
    /// An instruction or action line.
    Instruction(InstructionItem),
    /// A standalone label line (`ofs0145:`, `loc0345:`).
    Label(LabelItem),
    /// A standalone `;` comment line.
    Comment(CommentItem),
    /// A keyword directive line.
    Keyword(KeywordLine),
    /// An AVM2 exception range line.
    Try(TryItem),
    /// The AVM1 constant-pool directive.
    ConstantPool(ConstantPoolItem),
    /// A braced container block.
    Block(Box<BlockItem>),
    /// AVM2 method header lines.
    MethodHeader(MethodHeaderItem),
    /// AVM2 body numeric header lines.
    BodyHeader(BodyHeaderItem),
    /// AVM2 trait header block.
    TraitHeader(TraitHeaderItem),
}

impl Line {
    /// Append this line's item to a token stream. The
    /// caller owns the following `push()` (line break).
    pub fn format_into(&self, tokens: &mut crate::Tokens) {
        match self {
            Line::Instruction(item) => tokens.append(item.clone()),
            Line::Label(item) => tokens.append(item.clone()),
            Line::Comment(item) => tokens.append(item.clone()),
            Line::Keyword(item) => tokens.append(item.clone()),
            Line::Try(item) => tokens.append(item.clone()),
            Line::ConstantPool(item) => tokens.append(item.clone()),
            Line::Block(item) => tokens.append((**item).clone()),
            Line::MethodHeader(item) => tokens.append(item.clone()),
            Line::BodyHeader(item) => tokens.append(item.clone()),
            Line::TraitHeader(item) => tokens.append(item.clone()),
        }
    }

    /// Wrap this single line in a token stream.
    #[must_use]
    pub fn tokens(&self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        self.format_into(&mut result);
        result
    }
}

/// A flat block of listing lines, one per line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct ListingItem {
    /// Lines in order.
    pub lines: Vec<Line>,
}

impl ListingItem {
    /// Construct a listing block.
    #[must_use]
    pub fn new(lines: Vec<Line>) -> Self {
        Self { lines }
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for ListingItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        for line in &self.lines {
            line.format_into(&mut tokens);
            tokens.push();
        }
        tokens.format(out, config, format)
    }
}

/// A braced container block: a header instruction line
/// with ` {`, the body lines, then `}` — the AVM1
/// function/try/with body shape. Indentation of the body
/// is whatever the surrounding stream carries; the item
/// itself adds none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct BlockItem {
    /// Header instruction (e.g. `DefineFunction2 …`).
    pub header: InstructionItem,
    /// Body lines.
    pub lines: Vec<Line>,
}

impl BlockItem {
    /// Construct a container block.
    #[must_use]
    pub fn new(header: InstructionItem, lines: Vec<Line>) -> Self {
        Self { header, lines }
    }

    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for BlockItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        tokens.append(self.header.clone());
        tokens.append(" {");
        tokens.push();
        for line in &self.lines {
            line.format_into(&mut tokens);
            tokens.push();
        }
        tokens.append("}");
        tokens.format(out, config, format)
    }
}

/// A whole AVM2 method listing (`MethodInfo`/`MethodBody`
/// ASM shape): optional `method` framing with its header,
/// optional `body` framing with numeric header and trait
/// headers, the `code` section (label lines dedented
/// three levels, as in the upstream listing format), and
/// exception ranges after `end ; code`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct MethodListingItem {
    /// Method header, when the listing carries method
    /// framing (`method … end ; method`); `None` for a
    /// bare body/code listing.
    pub header: Option<MethodHeaderItem>,
    /// Body numeric header, when the listing carries body
    /// framing (`body … end ; body`).
    pub body: Option<BodyHeaderItem>,
    /// Body trait headers, each closed by `end ; trait`.
    pub traits: Vec<TraitHeaderItem>,
    /// Code lines (instructions, labels, comments, nested
    /// blocks, …).
    pub code: Vec<Line>,
    /// Exception ranges, emitted after `end ; code`.
    pub exceptions: Vec<TryItem>,
}

impl MethodListingItem {
    /// Wrap in a token stream.
    #[must_use]
    pub fn tokens(self) -> crate::Tokens {
        let mut result = crate::Tokens::new();
        result.append(self);
        result
    }
}

impl ItemFormat for MethodListingItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let mut tokens = crate::Tokens::new();
        if let Some(header) = &self.header {
            tokens.append(KeywordLine::new("method", ""));
            tokens.indent();
            tokens.push();
            tokens.append(header.clone());
            tokens.push();
        }
        if let Some(body) = &self.body {
            tokens.push();
            tokens.append(KeywordLine::new("body", ""));
            tokens.indent();
            tokens.push();
            tokens.append(body.clone());
            tokens.push();
            for trait_ in &self.traits {
                tokens.append(trait_.clone());
                tokens.push();
                tokens.append(KeywordLine::new("end", "; trait"));
                tokens.push();
            }
        }
        tokens.push();
        tokens.append(KeywordLine::new("code", ""));
        tokens.indent();
        tokens.push();
        for line in &self.code {
            if let Line::Label(label) = line {
                tokens.unindent();
                tokens.unindent();
                tokens.unindent();
                tokens.append(label.clone());
                tokens.push();
                tokens.indent();
                tokens.indent();
                tokens.indent();
                continue;
            }
            line.format_into(&mut tokens);
            tokens.push();
        }
        tokens.unindent();
        tokens.append(KeywordLine::new("end", "; code"));
        tokens.push();
        for exception in &self.exceptions {
            tokens.append(exception.clone());
            tokens.push();
        }
        if self.body.is_some() {
            tokens.unindent();
            tokens.append(KeywordLine::new("end", "; body"));
            tokens.push();
        }
        if self.header.is_some() {
            tokens.unindent();
            tokens.append(KeywordLine::new("end", "; method"));
            tokens.push();
        }
        tokens.format(out, config, format)
    }
}
