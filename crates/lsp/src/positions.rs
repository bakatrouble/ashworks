//! LSP position mapping.
//!
//! LSP positions are 0-based `(line, character)` pairs where
//! `character` counts code units in the negotiated
//! [`PositionEncoding`] (UTF-8 bytes, UTF-16 units, or UTF-32
//! chars). The compiler frontends do not share that unit:
//! `asc-frontend` spans carry a byte `offset` plus a 1-based
//! line and a char-based column, while `flex-mxml`
//! diagnostics carry 1-based line/column only. Every
//! conversion here goes through the document text, so
//! non-ASCII content (CJK BMP chars: 3 UTF-8 bytes, 1 UTF-16
//! unit, 1 UTF-32 char; emoji astral chars: 4 bytes, 2 units,
//! 1 char) maps correctly in any negotiated encoding
//! regardless of the source diagnostic's column unit.
//!
//! Line splitting follows the LSP convention: lines are separated
//! by `\n`; a `\r` immediately before the `\n` (or at end of text)
//! belongs to the line terminator, not the line content.

use serde_json::Value;

/// The negotiated position encoding: what one `character`
/// column unit counts. The server default is UTF-16 (the LSP
/// default when `positionEncodings` is absent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PositionEncoding {
    /// Columns count UTF-8 bytes.
    Utf8,
    /// Columns count UTF-16 code units (the LSP default).
    #[default]
    Utf16,
    /// Columns count Unicode scalar values (chars).
    Utf32,
}

impl PositionEncoding {
    /// The `positionEncoding` string for `InitializeResult`.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            PositionEncoding::Utf8 => "utf-8",
            PositionEncoding::Utf16 => "utf-16",
            PositionEncoding::Utf32 => "utf-32",
        }
    }

    /// Code units one char occupies in this encoding.
    fn units(self, ch: char) -> u32 {
        match self {
            PositionEncoding::Utf8 => sat_u32(ch.len_utf8()),
            PositionEncoding::Utf16 => sat_u32(ch.len_utf16()),
            PositionEncoding::Utf32 => 1,
        }
    }

    /// Code units in a whole line slice under this encoding.
    fn slice_units(self, slice: &str) -> u32 {
        match self {
            PositionEncoding::Utf8 => sat_u32(slice.len()),
            PositionEncoding::Utf16 => sat_u32(slice.encode_utf16().count()),
            PositionEncoding::Utf32 => sat_u32(slice.chars().count()),
        }
    }
}

/// Pick the encoding for a session from `initialize` params:
/// the client's first supported entry in
/// `capabilities.general.positionEncodings` (client preference
/// order), else UTF-16 (absent, empty, or unsupported-only).
#[must_use]
pub fn negotiate_position_encoding(params: &Value) -> PositionEncoding {
    let Some(encodings) = params
        .get("capabilities")
        .and_then(|caps| caps.get("general"))
        .and_then(|general| general.get("positionEncodings"))
        .and_then(Value::as_array)
    else {
        return PositionEncoding::Utf16;
    };
    for encoding in encodings {
        match encoding.as_str() {
            Some("utf-8") => return PositionEncoding::Utf8,
            Some("utf-16") => return PositionEncoding::Utf16,
            Some("utf-32") => return PositionEncoding::Utf32,
            _ => {}
        }
    }
    PositionEncoding::Utf16
}

/// A 0-based LSP position; `character` counts code units of
/// the negotiated [`PositionEncoding`] from the line start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LspPosition {
    /// 0-based line index.
    pub line: u32,
    /// 0-based column in negotiated-encoding code units.
    pub character: u32,
}

impl LspPosition {
    /// Build a position.
    #[must_use]
    pub const fn new(line: u32, character: u32) -> Self {
        Self { line, character }
    }
}

/// Saturating `usize` -> `u32` for source positions.
#[must_use]
pub fn sat_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Byte offset of the start of 0-based `line` in `text`, or `None`
/// when `text` has no such line. A text ending in `\n` has a final
/// empty line starting at `text.len()`.
#[must_use]
pub fn line_start_offset(text: &str, line: u32) -> Option<usize> {
    if line == 0 {
        return Some(0);
    }
    let mut current = 0u32;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            current += 1;
            if current == line {
                return Some(index + 1);
            }
        }
    }
    None
}

/// Content end of the line starting at `start`: the byte before
/// its `\n` (and before a `\r` belonging to that terminator), or
/// the end of text.
#[must_use]
pub fn line_content_end(text: &str, start: usize) -> usize {
    let tail = &text[start..];
    let mut end = tail.find('\n').map_or(text.len(), |at| start + at);
    if end > start && text.as_bytes().get(end - 1) == Some(&b'\r') {
        end -= 1;
    }
    end
}

/// LSP position of byte `offset` in `text` under `encoding`.
/// The offset is clamped to the text and snapped down to a
/// char boundary.
#[must_use]
pub fn offset_to_position(text: &str, offset: usize, encoding: PositionEncoding) -> LspPosition {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let prefix = &text[..offset];
    let line = sat_u32(prefix.matches('\n').count());
    let line_start = prefix.rfind('\n').map_or(0, |at| at + 1);
    let character = encoding.slice_units(&text[line_start..offset]);
    LspPosition::new(line, character)
}

/// Byte offset of LSP `position` in `text` under `encoding`, or
/// `None` when the position names a line past the end of the
/// text or a column past the end of its line. A column
/// landing inside a multi-unit character (inside a surrogate
/// pair for UTF-16, inside a multi-byte char for UTF-8) snaps
/// down to the start of that character (clients are not
/// supposed to send such positions; the snap keeps the splice
/// on a char boundary).
#[must_use]
pub fn position_to_offset(
    text: &str,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<usize> {
    let start = line_start_offset(text, position.line)?;
    let end = line_content_end(text, start);
    let mut units = 0u32;
    let mut last_start = start;
    for (at, ch) in text[start..end].char_indices() {
        if units == position.character {
            return Some(start + at);
        }
        if units > position.character {
            return Some(last_start);
        }
        last_start = start + at;
        units += encoding.units(ch);
    }
    (units == position.character).then_some(end)
}

/// Byte offset of the 1-based `(line, column)` a frontend
/// diagnostic carries, where `column` counts Unicode scalar
/// values (chars) — the unit both `asc-frontend` lexer columns
/// and `flex-mxml` locator columns use. Clamped to the end of
/// the named line; a line past the text clamps to `text.len()`.
#[must_use]
pub fn line_col_to_offset(text: &str, line: u32, column: u32) -> usize {
    let line_index = line.saturating_sub(1);
    let Some(start) = line_start_offset(text, line_index) else {
        return text.len();
    };
    let end = line_content_end(text, start);
    let extra: usize = text[start..end]
        .chars()
        .take(usize::try_from(column.saturating_sub(1)).unwrap_or(usize::MAX))
        .map(char::len_utf8)
        .sum();
    start + extra
}

/// LSP range covering the single character at byte `offset`
/// under `encoding` (zero-width when `offset` is at end of text).
#[must_use]
pub fn range_at_offset(
    text: &str,
    offset: usize,
    encoding: PositionEncoding,
) -> (LspPosition, LspPosition) {
    let start = offset_to_position(text, offset, encoding);
    let clamped = offset.min(text.len());
    let end_offset = text[clamped..]
        .chars()
        .next()
        .map_or(clamped, |ch| clamped + ch.len_utf8());
    let end = offset_to_position(text, end_offset, encoding);
    (start, end)
}
