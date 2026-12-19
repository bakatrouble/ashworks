//! Byte-offset spans and labeled spans: the payload a
//! diagnostic carries for pretty rendering (FLEX-325).

/// A byte-offset span into a label's source text (the shape
/// `asc-parser`'s `Span { offset, len }` and token-index →
/// byte conversion already produce: `start = offset`,
/// `end = offset + len`). Not a line/column pair: line and
/// character column are derived from the source at render
/// time, so wide characters cannot skew the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByteSpan {
    /// First byte of the span.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
}

impl ByteSpan {
    /// A span, tolerating a reversed pair by swapping.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        if end < start {
            Self {
                start: end,
                end: start,
            }
        } else {
            Self { start, end }
        }
    }

    /// A zero-width span at `offset`.
    #[must_use]
    pub const fn point(offset: usize) -> Self {
        Self {
            start: offset,
            end: offset,
        }
    }

    /// Span length in bytes.
    #[must_use]
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Whether the span covers no bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// The span covering `len_chars` characters starting at
    /// the 1-based `(line, column)` character position in
    /// `source` (the column convention the legacy caret
    /// renderers use: `col - 1` characters precede the
    /// caret). `None` when the position is outside the
    /// source; the length clamps to the rest of the line.
    #[must_use]
    pub fn at_line_col(source: &str, line: u32, column: u32, len_chars: usize) -> Option<Self> {
        if line == 0 || column == 0 || len_chars == 0 {
            return None;
        }
        let mut offset = 0usize;
        for _ in 1..line {
            let nl = source[offset..].find('\n')? + offset;
            offset = nl + 1;
        }
        let line_text = &source[offset..];
        let line_text = match line_text.find('\n') {
            Some(at) => &line_text[..at],
            None => line_text,
        };
        let mut start = offset;
        for _ in 1..column {
            start += line_text[start - offset..].chars().next()?.len_utf8();
        }
        let mut end = start;
        for _ in 0..len_chars {
            let rest = &source[end..];
            let rest = match rest.find('\n') {
                Some(at) => &rest[..at],
                None => rest,
            };
            end += rest.chars().next()?.len_utf8();
        }
        Some(Self::new(start, end))
    }

    /// [`Self::at_line_col`] with the length taken from the
    /// token at the position: the run of identifier
    /// characters (`_`/`$`/alphanumeric) there, or the single
    /// character otherwise. Presentation helper for records
    /// recovered from legacy text headers, which carry a
    /// line/column but no span length.
    #[must_use]
    pub fn token_at_line_col(source: &str, line: u32, column: u32) -> Option<Self> {
        let start = Self::at_line_col(source, line, column, 1)?.start;
        let rest = &source[start..];
        let rest = match rest.find('\n') {
            Some(at) => &rest[..at],
            None => rest,
        };
        let mut len_chars = 0usize;
        for ch in rest.chars() {
            if ch == '_' || ch == '$' || ch.is_alphanumeric() {
                len_chars += 1;
            } else {
                break;
            }
        }
        Self::at_line_col(source, line, column, len_chars.max(1))
    }

    /// The whole 1-based `line` of `source` (without its
    /// newline), for records that carry a line but no
    /// column. `None` when the line is past the end.
    #[must_use]
    pub fn line_span(source: &str, line: u32) -> Option<Self> {
        if line == 0 {
            return None;
        }
        let mut offset = 0usize;
        for _ in 1..line {
            offset = source[offset..].find('\n')? + offset + 1;
        }
        if offset > source.len() {
            return None;
        }
        let rest = &source[offset..];
        let len = rest.find('\n').unwrap_or(rest.len());
        let end = offset + len;
        // An empty line still needs a caret position: fall
        // back to the point span (renderers widen it).
        Some(Self::new(offset, end.max(offset)))
    }

    /// `(line, column)` of `offset` in `source`, both
    /// 1-based character positions (`None` off-boundary or
    /// past the end).
    #[must_use]
    pub fn line_col(source: &str, offset: usize) -> Option<(u32, u32)> {
        if offset > source.len() || !source.is_char_boundary(offset) {
            return None;
        }
        let before = &source[..offset];
        let line = u32::try_from(before.matches('\n').count()).ok()? + 1;
        let col_start = before.rfind('\n').map_or(0, |at| at + 1);
        let column = u32::try_from(before[col_start..].chars().count()).ok()? + 1;
        Some((line, column))
    }
}

/// One labeled span of a diagnostic: a secondary (context)
/// or the primary span, with its source text when the
/// caller has it (pretty rendering needs the text; without
/// it the label contributes only its location to `Short`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanLabel {
    /// Byte-offset span into `source`.
    pub span: ByteSpan,
    /// Source path as printed (`None` for anonymous text).
    pub file: Option<String>,
    /// The source text the span indexes into.
    pub source: Option<String>,
    /// 1-based line of `source` byte 0 (excerpt sources).
    pub line_start: u32,
    /// Label text under the span (may be empty).
    pub message: String,
    /// Primary (error/warning anchor) vs context span.
    pub primary: bool,
}

impl SpanLabel {
    /// The primary span, with its file and source text.
    #[must_use]
    pub fn primary(
        file: Option<String>,
        source: Option<String>,
        span: ByteSpan,
        message: impl Into<String>,
    ) -> Self {
        Self {
            span,
            file,
            source,
            line_start: 1,
            message: message.into(),
            primary: true,
        }
    }

    /// A context span (secondary location, e.g. where a
    /// name was defined).
    #[must_use]
    pub fn context(
        file: Option<String>,
        source: Option<String>,
        span: ByteSpan,
        message: impl Into<String>,
    ) -> Self {
        Self {
            primary: false,
            ..Self::primary(file, source, span, message)
        }
    }

    /// Set the 1-based line of `source` byte 0 (for excerpt
    /// sources that start mid-file).
    #[must_use]
    pub fn with_line_start(mut self, line_start: u32) -> Self {
        self.line_start = line_start.max(1);
        self
    }
}
