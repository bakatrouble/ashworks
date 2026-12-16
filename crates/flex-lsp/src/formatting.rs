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
//! is AS3-only) also answer `null`; range formatting is not
//! implemented (the formatter rewrites from the file start,
//! so a subrange has no honest depth context).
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

use asformat_cli::{FormatOptions, format_source};
use serde_json::{Value, json};

use crate::documents::{DocumentKind, DocumentStore, text_document_uri};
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
