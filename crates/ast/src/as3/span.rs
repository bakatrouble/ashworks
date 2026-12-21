//! Byte-offset + line/column span for one AS3 token or node
//! (moved out of the `asc-parser` lexer, which re-exports it).

/// Byte-offset + line/column span for one token or node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Span {
    pub offset: usize,
    pub len: usize,
    pub line: u32,
    pub column: u32,
}

impl Span {
    /// The zero span carried by hand-built / synthesized nodes
    /// (line 0 is the synthetic marker the emitter ignores).
    /// Prefer the spanless constructors (`Expr::spanless`,
    /// `TypeRef::any_spanless`, …) over spelling this directly.
    pub const ZERO: Self = Self {
        offset: 0,
        len: 0,
        line: 0,
        column: 0,
    };

    #[must_use]
    pub fn end(&self) -> usize {
        self.offset + self.len
    }
}
