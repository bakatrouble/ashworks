//! `textDocument/prepareRename` and `textDocument/rename` for
//! ActionScript documents.
//!
//! The seed resolves exactly like hover/definition
//! (`super::lookup_with_resolver`); the edits are the verified
//! occurrences [`super::references::occurrences`] computes for
//! references — declaration token included, every occurrence
//! resolver-verified to the same declaration, so shadowed
//! same-named locals, strings, and comments are never rewritten.
//! Renaming therefore edits precisely the tokens references
//! would report, and nothing else.
//!
//! Boundaries (all answering `null`, never a partial edit):
//!
//! - External imports: the seed hit is the import binding
//!   itself; renaming it would desynchronize the import path.
//! - Builtins (already excluded by the shared lookup).
//! - Member reads whose receiver type the resolver cannot
//!   know (dynamic/untyped receivers) produce no verified
//!   occurrence and are left untouched — the same boundary
//!   references documents; a rename may thus miss such uses
//!   rather than guess at them.
//! - `newName` must lex (via the shared `tokenize_all`) as
//!   exactly one identifier token: keywords, leading digits,
//!   whitespace, and empty names answer `null`.
//!
//! `prepareRename` returns the cursor token's range plus the
//! current name as placeholder, without computing occurrences.

use std::collections::BTreeMap;

use ash_asc_parser::lexer::{Span, TokenKind};
use ash_asc_semantics::semantics::BindingKind;
use serde_json::{Value, json};

use crate::documents::{Document, DocumentStore};
use crate::positions::{self, LspPosition, PositionEncoding};

use super::references;
use super::{lookup_with_resolver, span_range};

/// `textDocument/prepareRename` result for `position`, or
/// `null` when nothing renamable resolves there.
pub(crate) fn prepare_rename(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (_, hit, _) = lookup_with_resolver(doc, docs, position, encoding)?;
    if matches!(hit.kind, BindingKind::Import { .. }) {
        return None;
    }
    let token = token_at(&doc.text, position, encoding)?;
    if doc.text[token.offset..token.end()] != hit.name {
        return None;
    }
    Some(json!({
        "range": span_range(&doc.text, token, encoding),
        "placeholder": hit.name,
    }))
}

/// `textDocument/rename` result (`WorkspaceEdit.changes`) for
/// `position` → `new_name`, or `null` when the position does
/// not resolve to a renamable declaration or `new_name` is not
/// a single identifier.
pub(crate) fn rename(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    new_name: &str,
    encoding: PositionEncoding,
) -> Option<Value> {
    valid_new_name(new_name)?;
    let (hit, parsed, found) = references::occurrences(doc, docs, position, true, encoding)?;
    if matches!(hit.kind, BindingKind::Import { .. }) {
        return None;
    }
    let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (index, span) in found {
        let declaring = &parsed[index];
        changes
            .entry(declaring.doc.uri.clone())
            .or_default()
            .push(json!({
                "range": span_range(&declaring.doc.text, span, encoding),
                "newText": new_name,
            }));
    }
    let changes: serde_json::Map<String, Value> = changes
        .into_iter()
        .map(|(uri, edits)| (uri, Value::Array(edits)))
        .collect();
    Some(json!({"changes": changes}))
}

/// Whether `new_name` lexes as exactly one identifier token
/// (keywords lex to their keyword kinds, never `Ident`).
fn valid_new_name(new_name: &str) -> Option<()> {
    let (tokens, errors) = ash_asc_parser::lexer::tokenize_all(new_name);
    if !errors.is_empty() {
        return None;
    }
    let mut idents = tokens.iter().filter(|token| token.kind != TokenKind::Eof);
    match (idents.next(), idents.next()) {
        (Some(token), None) if matches!(&token.kind, TokenKind::Ident(name) if name == new_name) => {
            Some(())
        }
        _ => None,
    }
}

/// `Span` of the identifier token covering `position` in
/// `text` (inclusive-end containment, like the resolver).
pub(super) fn token_at(
    text: &str,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Span> {
    let offset = positions::position_to_offset(text, position, encoding)?;
    let is_part = |ch: char| ch.is_alphanumeric() || ch == '_' || ch == '$';
    let mut start = offset;
    while start > 0 {
        let ch = text[..start].chars().next_back()?;
        if !is_part(ch) {
            break;
        }
        start -= ch.len_utf8();
    }
    let first = text[start..].chars().next()?;
    if start == offset && !is_part(first) {
        return None;
    }
    let mut end = offset;
    for (at, ch) in text[offset..].char_indices() {
        if !is_part(ch) {
            break;
        }
        end = offset + at + ch.len_utf8();
    }
    if start == end {
        return None;
    }
    Some(Span {
        offset: start,
        len: end - start,
        line: 0,
        column: 0,
    })
}
