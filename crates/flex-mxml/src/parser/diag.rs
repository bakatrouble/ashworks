//! Document-level diagnostic constructors shared by the `parse` /
//! `parse_all` entry points in `mod.rs`: EOF shapes, trailing-misc
//! shapes, and the language-tag root InvalidToken.

use super::checks;
use super::{Cursor, Open, ParseError, Tok};

/// Diagnostic for a document with no root element token: inputs of at
/// most three bytes report premature EOF at `1:1`; longer inputs
/// (prolog-only decl, whitespace padding) report the empty-token
/// InvalidToken at the EOF position (reference-probed boundary).
pub(super) fn empty_document_error(source: &str) -> ParseError {
    if source.len() <= 3 {
        return ParseError::PrematureEndOfFile;
    }
    let line = u32::try_from(source.matches('\n').count()).unwrap_or(u32::MAX) + 1;
    let last_line_len = source.rsplit('\n').next().map_or(0, str::len);
    let col = u32::try_from(last_line_len).unwrap_or(u32::MAX) + 1;
    ParseError::EmptyDocument { line, col }
}

/// Xerces fatal at EOF inside open elements (`PrematureEOF` family):
/// the SAX scanner reports `XML document structures must start and end
/// within the same entity.` at the EOF locator position before the
/// grammar ever runs, so a token stream that simply runs out maps here.
pub(super) fn eof_structures_error(source: &str) -> ParseError {
    let (line, col) = checks::position_after(source, source.len());
    ParseError::ScannerError {
        message: "XML document structures must start and end within the same entity.".to_string(),
        line,
        col,
        colon: false,
    }
}

pub(super) fn map_unexpected_end(error: ParseError, source: &str) -> ParseError {
    if error == ParseError::UnexpectedEnd {
        eof_structures_error(source)
    } else {
        error
    }
}

/// `parseApplication` expects a START_ELEMENT root: a language tag there
/// is the JavaCC `InvalidToken` following the empty stream-start token.
/// Its position is the SAX locator just past the root start tag (the
/// first token's begin position, `MxmlScanner.assignTokenPosition`).
pub(super) fn root_language_error(open: &Open, source: &str) -> ParseError {
    let bytes = source.as_bytes();
    let mut i = bytes.iter().position(|&b| b == b'<').unwrap_or(0);
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        if quote == Some(bytes[i]) {
            quote = None;
        } else if quote.is_none() && (bytes[i] == b'"' || bytes[i] == b'\'') {
            quote = Some(bytes[i]);
        } else if quote.is_none() && bytes[i] == b'>' {
            break;
        }
        i += 1;
    }
    let (line, col) = checks::position_after(source, (i + 1).min(source.len()));
    ParseError::InvalidToken {
        parent: String::new(),
        child: format!("<{}>", open.tag.qualified()),
        line,
        col,
    }
}

/// Trailing markup after the root element: an element is
/// `InvalidMarkupAfterRootElement` at its name, character data is
/// `ContentIllegalInTrailingMisc` at its first character.
pub(super) fn trailing_error(cursor: &Cursor) -> Option<ParseError> {
    match cursor.peek() {
        Some(Tok::Open { tag, .. }) => Some(ParseError::TrailingContent {
            line: tag.line,
            col: tag.col.saturating_add(1),
        }),
        Some(Tok::Text(_, line, col)) => Some(ParseError::TrailingText {
            line: *line,
            col: *col,
        }),
        Some(Tok::Close { line, col, .. }) => Some(ParseError::TrailingContent {
            line: *line,
            col: col.saturating_add(1),
        }),
        None => None,
    }
}
