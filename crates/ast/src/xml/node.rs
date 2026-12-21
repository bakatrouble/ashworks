//! The XML tree: elements, fragments, text, CDATA, comments, PIs,
//! declarations, and `{…}` holes, generic over the hole payload
//! `H` (for E4X the hole is an embedded expression; for the lexer
//! it is the embedded source, mapped to an expression by the
//! parser).

/// Byte range + 1-based line/column of one XML node, as written in
/// the source. The zero range marks hand-built nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XmlRange {
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub column: u32,
}

impl XmlRange {
    /// The zero range carried by hand-built / synthesized nodes.
    pub const ZERO: Self = Self {
        start: 0,
        end: 0,
        line: 0,
        column: 0,
    };

    /// Range `start..end` beginning at (`line`, `column`).
    #[must_use]
    pub const fn new(start: usize, end: usize, line: u32, column: u32) -> Self {
        Self {
            start,
            end,
            line,
            column,
        }
    }

    /// Exclusive end offset.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.end
    }
}

/// A tag or attribute name as written, split into prefix and local
/// parts at the first `:` (`ns:local`); a name without `:` has no
/// prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlQName {
    pub prefix: Option<String>,
    pub local: String,
}

impl XmlQName {
    /// Build from prefix/local parts.
    #[must_use]
    pub fn new(prefix: Option<String>, local: String) -> Self {
        Self { prefix, local }
    }

    /// Split a written name (`prefix:local` or `local`) at its
    /// first colon.
    #[must_use]
    pub fn from_written(written: &str) -> Self {
        match written.split_once(':') {
            Some((prefix, local)) => Self {
                prefix: Some(prefix.to_string()),
                local: local.to_string(),
            },
            None => Self {
                prefix: None,
                local: written.to_string(),
            },
        }
    }

    /// The name as written (`prefix:local` or `local`).
    #[must_use]
    pub fn written(&self) -> String {
        match &self.prefix {
            Some(prefix) => format!("{prefix}:{}", self.local),
            None => self.local.clone(),
        }
    }
}

impl std::fmt::Display for XmlQName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.written())
    }
}

/// A tag name: written, computed from a `{…}` hole (`<{e}>`), or
/// empty (the `</>` close).
#[derive(Clone, Debug, PartialEq)]
pub enum XmlName<H> {
    /// `name` / `ns:name`, as written.
    Named(XmlQName),
    /// `{expr}` in name position.
    Computed(H),
    /// No name (`</>`).
    Empty,
}

/// One attribute value.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlAttrValue<H> {
    /// Quoted text: entity/escape-decoded value plus the quote
    /// character as written (`"` or `'`).
    Quoted { decoded: String, quote: char },
    /// `name={expr}`.
    Hole(H),
}

/// One attribute. A bare `{…}` in tag position is an attribute
/// whose name is [`XmlName::Computed`] and whose value is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct XmlAttr<H> {
    pub name: XmlName<H>,
    /// `None` for a valueless attribute (`<a disabled>`).
    pub value: Option<XmlAttrValue<H>>,
    pub span: XmlRange,
}

/// An element: `<name attrs>children</name>`, `<name attrs/>`, or a
/// recovered element whose close tag was mismatched, empty, or
/// missing (`recovered` marks those; `close_name` keeps the close
/// name as written when there was one).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlElement<H> {
    pub name: XmlName<H>,
    pub attrs: Vec<XmlAttr<H>>,
    pub children: Vec<XmlNode<H>>,
    pub self_closing: bool,
    /// Close-tag name as written; `None` when self-closing or when
    /// the element was never closed.
    pub close_name: Option<XmlName<H>>,
    /// True when the close tag was mismatched, empty, computed
    /// against a written open (or vice versa), or missing at the
    /// end of the scanned range.
    pub recovered: bool,
    pub span: XmlRange,
}

/// A `<>…</>` fragment (an XML list literal in E4X). The close is
/// normally the empty `</>`; a named close is accepted and marked
/// `recovered`.
#[derive(Clone, Debug, PartialEq)]
pub struct XmlFragment<H> {
    pub children: Vec<XmlNode<H>>,
    /// Close-tag name as written; `None` when never closed.
    pub close_name: Option<XmlName<H>>,
    pub recovered: bool,
    pub span: XmlRange,
}

/// One XML node.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlNode<H> {
    /// `<name attrs>…</name>`.
    Element(Box<XmlElement<H>>),
    /// `<>…</>`.
    Fragment(Box<XmlFragment<H>>),
    /// Character data with entities and `\uXXXX` escapes decoded.
    Text { decoded: String, span: XmlRange },
    /// `<![CDATA[…]]>`: inner text verbatim (never decoded).
    CData { text: String, span: XmlRange },
    /// `<!--…-->`: inner text verbatim.
    Comment { text: String, span: XmlRange },
    /// `<?…?>`: inner text (target plus data) verbatim.
    Pi { text: String, span: XmlRange },
    /// `<!…>`: inner text verbatim (declarations; the E4X scanner
    /// rejects these in literal content, they exist for standalone
    /// XML documents).
    Decl { text: String, span: XmlRange },
    /// Verbatim markup: already-escaped source emitted as-is
    /// (hand-built trees and generation-time raw chunks; the
    /// scanners never produce it).
    Raw { text: String, span: XmlRange },
    /// A `{…}` embedded hole.
    Hole(H),
}

impl<H> XmlNode<H> {
    /// A verbatim markup node with the zero range (hand-built).
    #[must_use]
    pub fn raw(text: impl Into<String>) -> Self {
        Self::Raw {
            text: text.into(),
            span: XmlRange::ZERO,
        }
    }

    /// Source range of this node (holes carry their payload's own
    /// position, so they report the zero range here).
    #[must_use]
    pub fn span(&self) -> XmlRange {
        match self {
            XmlNode::Element(element) => element.span,
            XmlNode::Fragment(fragment) => fragment.span,
            XmlNode::Text { span, .. }
            | XmlNode::CData { span, .. }
            | XmlNode::Comment { span, .. }
            | XmlNode::Pi { span, .. }
            | XmlNode::Decl { span, .. }
            | XmlNode::Raw { span, .. } => *span,
            XmlNode::Hole(_) => XmlRange::ZERO,
        }
    }
}

/// One XML document or literal: a root node plus the whole range.
#[derive(Clone, Debug, PartialEq)]
pub struct XmlDoc<H> {
    pub root: XmlNode<H>,
    pub span: XmlRange,
}

impl<H> XmlDoc<H> {
    /// Wrap `root` with its own range as the document range.
    #[must_use]
    pub fn new(root: XmlNode<H>) -> Self {
        let span = root.span();
        Self { root, span }
    }

    /// An empty fragment document (recovery placeholder).
    #[must_use]
    pub fn empty_fragment() -> Self {
        Self {
            root: XmlNode::Fragment(Box::new(XmlFragment {
                children: Vec::new(),
                close_name: None,
                recovered: true,
                span: XmlRange::ZERO,
            })),
            span: XmlRange::ZERO,
        }
    }
}
