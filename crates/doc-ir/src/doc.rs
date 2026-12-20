//! The document IR: an owned, lifetime-free tree of layout nodes.
//!
//! A printer builds a [`Doc`] from its input tree and a renderer
//! ([`crate::render`]) walks it with a width budget, deciding each
//! [`Group`](Doc::Group) flat or broken. Semantics follow the
//! Wadler/Lindig pretty-printing model with one extension:
//! [`Fill`](Doc::Fill) decides per part instead of all-or-nothing.

/// One document node. Strings are owned, so a document can be built
/// from any input tree (borrowed or synthesized) and rendered later.
#[derive(Clone, Debug, PartialEq)]
pub enum Doc {
    /// Nothing.
    Empty,
    /// Verbatim text. May span lines (raw text, block comments,
    /// XML markup); the renderer tracks the column after the last
    /// line break in the text.
    Text(String),
    /// Siblings in order.
    Concat(Vec<Doc>),
    /// One extra indent level for line breaks inside.
    Indent(Box<Doc>),
    /// Render flat when the flat form (plus following content up to
    /// the next forced break) fits the remaining width, broken
    /// otherwise. In flat mode [`Line`](Doc::Line) is a space and
    /// [`SoftLine`](Doc::SoftLine) is empty; in broken mode both
    /// break to a new line at the current indent.
    Group(Box<Doc>),
    /// Parts joined by `separator`, one part at a time: a part is
    /// rendered flat when it (plus following content) fits, and
    /// its following separator breaks with it. Unlike a group, a
    /// fill does not break every part because the first one did
    /// not fit on the opening line.
    Fill {
        separator: Box<Doc>,
        parts: Vec<Doc>,
    },
    /// `flat` in flat mode, `broken` in broken mode.
    FlatAlt { flat: Box<Doc>, broken: Box<Doc> },
    /// Space when flat, newline when broken.
    Line,
    /// Empty when flat, newline when broken.
    SoftLine,
    /// Always a newline, whatever the mode.
    HardLine,
}

impl Doc {
    /// The empty document.
    #[must_use]
    pub fn empty() -> Self {
        Self::Empty
    }

    /// Verbatim text.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Siblings rendered in order.
    #[must_use]
    pub fn concat(docs: impl IntoIterator<Item = Doc>) -> Self {
        Self::Concat(docs.into_iter().collect())
    }

    /// `inner` at one extra indent level.
    #[must_use]
    pub fn indent(inner: Doc) -> Self {
        Self::Indent(Box::new(inner))
    }

    /// A width-decided group (see [`Doc::Group`]).
    #[must_use]
    pub fn group(inner: Doc) -> Self {
        Self::Group(Box::new(inner))
    }

    /// Flat/broken alternative (see [`Doc::FlatAlt`]).
    #[must_use]
    pub fn flat_alt(flat: Doc, broken: Doc) -> Self {
        Self::FlatAlt {
            flat: Box::new(flat),
            broken: Box::new(broken),
        }
    }

    /// Parts joined by `separator` with per-part breaking (see
    /// [`Doc::Fill`]).
    #[must_use]
    pub fn fill(separator: Doc, parts: impl IntoIterator<Item = Doc>) -> Self {
        Self::Fill {
            separator: Box::new(separator),
            parts: parts.into_iter().collect(),
        }
    }

    /// `docs` interleaved with `separator` (cloned between items).
    #[must_use]
    pub fn join(separator: &Doc, docs: impl IntoIterator<Item = Doc>) -> Self {
        let mut out: Vec<Doc> = Vec::new();
        for (index, doc) in docs.into_iter().enumerate() {
            if index > 0 {
                out.push(separator.clone());
            }
            out.push(doc);
        }
        Self::Concat(out)
    }

    /// Space-or-newline (see [`Doc::Line`]).
    #[must_use]
    pub const fn line() -> Self {
        Self::Line
    }

    /// Empty-or-newline (see [`Doc::SoftLine`]).
    #[must_use]
    pub const fn soft_line() -> Self {
        Self::SoftLine
    }

    /// Always a newline.
    #[must_use]
    pub const fn hardline() -> Self {
        Self::HardLine
    }

    /// One empty line: two hard breaks (ends the current line,
    /// then an empty one). Where a line is already ended this
    /// yields one blank line.
    #[must_use]
    pub fn blank_line() -> Self {
        Self::Concat(vec![Self::HardLine, Self::HardLine])
    }

    /// True when the document renders nothing (empty text and
    /// empty containers included).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Empty => true,
            Self::Text(text) => text.is_empty(),
            Self::Concat(docs) => docs.iter().all(Self::is_empty),
            Self::Indent(inner) | Self::Group(inner) => inner.is_empty(),
            Self::Fill { parts, .. } => parts.iter().all(Self::is_empty),
            Self::FlatAlt { flat, broken } => flat.is_empty() && broken.is_empty(),
            Self::Line | Self::SoftLine | Self::HardLine => false,
        }
    }

    /// Render with `options` (see [`crate::RenderOptions`]).
    #[must_use]
    pub fn render(&self, options: &crate::RenderOptions) -> String {
        crate::render::render(self, options)
    }
}

impl From<&str> for Doc {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<String> for Doc {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}
