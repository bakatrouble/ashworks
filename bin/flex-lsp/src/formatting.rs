//! `textDocument/formatting`: whole-document formatting via
//! the shared `asformat-cli` formatter (no formatting logic
//! lives in this crate).
//!
//! The result is always a single `TextEdit` covering the
//! whole document, replaced by the formatter's output —
//! returned even when the text is already formatted (the
//! edit is then a no-op replacement). `format_source` is
//! parse-gated: a document that does not lex/parse is refused
//! (`Err`, answered `null` here), never partially reformatted.
//! Non-ActionScript documents (MXML included — the formatter
//! is AS3-only) also answer `null`. Range formatting (see
//! [`range_formatting`]) emits only the whole lines inside
//! the requested range that the whole-document formatter
//! would change, and answers `null` whenever its changes
//! reach outside that range.
//!
//! `FormattingOptions` mapping onto `FormatOptions`:
//!
//! - `insertSpaces` → `use_spaces` (absent/non-bool: default
//!   `false`, the formatter default);
//! - `tabSize` → `tab_size`, clamped to at most 64 (a client
//!   sending a huge value must not turn indent generation
//!   into a huge allocation; `0` passes through and the
//!   formatter clamps it to 1 when spaces are in use);
//! - `insertFinalNewline` → `insert_final_newline` (absent:
//!   formatter default `true`);
//! - `trimTrailingWhitespace` / `trimFinalNewlines` / other
//!   keys: documented ignores — the formatter never emits
//!   trailing whitespace outside verbatim token text and
//!   always ends with at most one final newline/configured
//!   blank cap, so `false` does not preserve trailing
//!   whitespace either. `max_blank_lines` keeps its default
//!   (no LSP-standard option maps to it).
//!
//! Missing `options` entirely yields formatter defaults.

use flex_sdk_cli::asformat::{FormatOptions, format_source};
use serde_json::{Value, json};

use crate::documents::{DocumentKind, DocumentStore, parse_position, text_document_uri};
use crate::positions::{self, PositionEncoding};

/// `textDocument/formatting` result for the document named by
/// `params` (with its `options`): one whole-document edit, or
/// `None` (answered `null`) for unknown/non-ActionScript/
/// unparseable documents.
pub(crate) fn formatting(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let uri = text_document_uri(params)?;
    let document = docs.get(&uri)?;
    if document.kind() != DocumentKind::ActionScript {
        return None;
    }
    let formatted = format_source(&document.text, &options_from_params(params)).ok()?;
    let end = positions::offset_to_position(&document.text, document.text.len(), encoding);
    Some(json!([{
        "range": {
            "start": {"line": 0, "character": 0},
            "end": {"line": end.line, "character": end.character},
        },
        "newText": formatted,
    }]))
}

/// `textDocument/rangeFormatting` result: the edits that
/// format exactly the lines inside `params.range` that the
/// whole-document formatter would change, or `None` (answered
/// `null`) when the formatter's changes reach outside the
/// range (or at its partial-line edges), the document is
/// unknown/non-ActionScript/unparseable, or the range is
/// malformed. The formatter rewrites from the file start, so
/// a subrange has no honest depth context of its own — the
/// only edits emitted are whole lines the formatter changed
/// that lie strictly inside the requested range; when it
/// changed nothing there, the answer is `[]`.
pub(crate) fn range_formatting(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let uri = text_document_uri(params)?;
    let document = docs.get(&uri)?;
    if document.kind() != DocumentKind::ActionScript {
        return None;
    }
    let range = params.get("range")?;
    let range_start = parse_position(range.get("start")?)?;
    let range_end = parse_position(range.get("end")?)?;
    let start_offset = positions::position_to_offset(&document.text, range_start, encoding)?;
    let end_offset = positions::position_to_offset(&document.text, range_end, encoding)?;
    if start_offset > end_offset {
        return None;
    }
    let formatted = format_source(&document.text, &options_from_params(params)).ok()?;
    if formatted == document.text {
        return Some(Value::Array(Vec::new()));
    }
    let (edit_start, edit_end, replacement) = range_lines_edit(&document.text, &formatted)?;
    if edit_start < start_offset || edit_end > end_offset {
        return None;
    }
    let start = positions::offset_to_position(&document.text, edit_start, encoding);
    let end = positions::offset_to_position(&document.text, edit_end, encoding);
    Some(json!([{
        "range": {
            "start": {"line": start.line, "character": start.character},
            "end": {"line": end.line, "character": end.character},
        },
        "newText": replacement,
    }]))
}

/// `(start offset, end offset, replacement)` covering the
/// lines that differ between `original` and `formatted`
/// (common line prefix/suffix trimmed): the edit replaces
/// original lines `[first, orig_suffix)` with the formatted
/// lines `[first, fmt_suffix)` (plus the newline joining to
/// the following identical line, when there is one). `None`
/// when the first differing line is past the original's end
/// (a pure append, whose insertion point cannot be expressed
/// as a replace-lines edit here).
fn range_lines_edit(original: &str, formatted: &str) -> Option<(usize, usize, String)> {
    let orig_lines: Vec<&str> = original.split('\n').collect();
    let fmt_lines: Vec<&str> = formatted.split('\n').collect();
    let mut first = 0usize;
    while first < orig_lines.len()
        && first < fmt_lines.len()
        && orig_lines[first] == fmt_lines[first]
    {
        first += 1;
    }
    if first >= orig_lines.len() {
        return None;
    }
    let mut orig_suffix = orig_lines.len();
    let mut fmt_suffix = fmt_lines.len();
    while orig_suffix > first
        && fmt_suffix > first
        && orig_lines[orig_suffix - 1] == fmt_lines[fmt_suffix - 1]
    {
        orig_suffix -= 1;
        fmt_suffix -= 1;
    }
    let edit_start = positions::line_start_offset(original, u32::try_from(first).ok()?)?;
    let edit_end = if orig_suffix < orig_lines.len() {
        positions::line_start_offset(original, u32::try_from(orig_suffix).ok()?)?
    } else {
        original.len()
    };
    let mut replacement = fmt_lines[first..fmt_suffix].join("\n");
    if orig_suffix < orig_lines.len() {
        replacement.push('\n');
    }
    Some((edit_start, edit_end, replacement))
}

/// Map LSP `options` onto formatter options (see module docs).
fn options_from_params(params: &Value) -> FormatOptions {
    let mut options = FormatOptions::default();
    let Some(lsp) = params.get("options") else {
        return options;
    };
    if let Some(insert_spaces) = lsp.get("insertSpaces").and_then(Value::as_bool) {
        options.use_spaces = insert_spaces;
    }
    if let Some(tab_size) = lsp.get("tabSize").and_then(Value::as_u64) {
        options.tab_size = usize::try_from(tab_size.min(64)).unwrap_or(4);
    }
    if let Some(insert_final) = lsp.get("insertFinalNewline").and_then(Value::as_bool) {
        options.insert_final_newline = insert_final;
    }
    options
}
