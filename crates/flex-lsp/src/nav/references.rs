//! `textDocument/references` for ActionScript documents.
//!
//! The seed position resolves exactly like hover/definition
//! ([`super::lookup_with_resolver`]): one declaration hit, or
//! `null` when nothing resolves there. Occurrence candidates are
//! every identifier token spelled like the hit's name in every
//! parsed open `.as` document (URI order, then offset order); a
//! candidate counts only when [`Resolver::symbol_at`] at its
//! start resolves to the same declaration (same file, name span,
//! name, and kind). Token spelling alone never counts —
//! occurrences inside strings or comments, and same-named
//! shadowed locals, resolve elsewhere (or nowhere) and drop out.
//!
//! Locations are the candidate tokens' own ranges. The
//! declaration occurrence (the token inside the hit's name span
//! in the declaring file) is included only when
//! `include_declaration` is set; a resolved symbol with no
//! remaining occurrences answers an empty array, while an
//! unresolvable position answers `null` like hover/definition.
//!
//! Import statements are occurrences too: the resolver binds an
//! import at its `import` keyword span, so the cursor on a path
//! segment resolves to nothing, but the keyword resolves to the
//! import target. An import whose last path segment is the
//! hit's name and whose keyword resolves to the hit therefore
//! contributes its last-segment token as a use location.
//!
//! Boundaries are the resolver's (see `docs/workflow/lsp.md`):
//! a member read counts only when the receiver's type is known
//! to the resolver (`this.`, a typed local/parameter, `new`,
//! a cast, a class name); dynamic/untyped receivers record a
//! use that resolves nowhere, so they neither seed nor appear.
//! Builtins answer `null` at the seed. An external import
//! (target not among the open documents) seeds at its import
//! binding, like definition, so its occurrences are the name
//! tokens resolving to that binding.

use asc_frontend::ast::{Import, PackageItem};
use asc_frontend::semantics::Resolver;
use serde_json::{Value, json};

use crate::documents::{Document, DocumentStore};
use crate::positions::{LspPosition, PositionEncoding};

use super::{Parsed, lookup_with_resolver, target};

/// `textDocument/references` result: `Location[]` for a resolved
/// symbol, `null` when the position does not resolve.
pub(crate) fn references(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    include_declaration: bool,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (resolver, hit, parsed) = lookup_with_resolver(doc, docs, position, encoding)?;
    target(&parsed, &hit)?;
    // `(document index, byte offset, location)`; the index keeps
    // URI order (the parsed vec follows the URI-ordered store).
    let mut found: Vec<(usize, usize, Value)> = Vec::new();
    for (index, parsed_doc) in parsed.iter().enumerate() {
        collect_occurrences(
            index,
            parsed_doc,
            &resolver,
            &hit,
            include_declaration,
            encoding,
            &mut found,
        );
        collect_import_occurrences(index, parsed_doc, &resolver, &hit, encoding, &mut found);
    }
    found.sort_by_key(|(index, offset, _)| (*index, *offset));
    found.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let locations = found.into_iter().map(|(_, _, location)| location).collect();
    Some(Value::Array(locations))
}

/// Whether `candidate` is the same declaration as `hit`.
fn same_declaration(
    candidate: &asc_frontend::semantics::SymbolHit,
    hit: &asc_frontend::semantics::SymbolHit,
) -> bool {
    candidate.file == hit.file
        && candidate.span == hit.span
        && candidate.name == hit.name
        && candidate.kind == hit.kind
}

/// Append every verified name-token occurrence of `hit` in one
/// document.
fn collect_occurrences(
    index: usize,
    parsed: &Parsed<'_>,
    resolver: &Resolver,
    hit: &asc_frontend::semantics::SymbolHit,
    include_declaration: bool,
    encoding: PositionEncoding,
    found: &mut Vec<(usize, usize, Value)>,
) {
    for token in identifier_spans(&parsed.doc.text, &hit.name) {
        let Some(candidate) = resolver.symbol_at(&parsed.doc.path, token.offset) else {
            continue;
        };
        if !same_declaration(&candidate, hit) {
            continue;
        }
        let is_declaration = parsed.doc.path == hit.file
            && hit.span.len > 0
            && token.offset >= hit.span.offset
            && token.end() <= hit.span.end();
        if is_declaration && !include_declaration {
            continue;
        }
        found.push((
            index,
            token.offset,
            json!({
                "uri": parsed.doc.uri,
                "range": super::span_range(&parsed.doc.text, token, encoding),
            }),
        ));
    }
}

/// Append the last-segment token of every import statement in
/// one document whose keyword resolves to `hit` (see module
/// docs). Import occurrences are uses, so they are kept
/// regardless of `include_declaration`.
fn collect_import_occurrences(
    index: usize,
    parsed: &Parsed<'_>,
    resolver: &Resolver,
    hit: &asc_frontend::semantics::SymbolHit,
    encoding: PositionEncoding,
    found: &mut Vec<(usize, usize, Value)>,
) {
    for package in &parsed.program.packages {
        for item in &package.items {
            let PackageItem::Import(import) = item else {
                continue;
            };
            if import.path.rsplit(['.', ':']).next() != Some(hit.name.as_str()) {
                continue;
            }
            let Some(candidate) = resolver.symbol_at(&parsed.doc.path, import.span.offset) else {
                continue;
            };
            if !same_declaration(&candidate, hit) {
                continue;
            }
            let Some(token) = import_name_token(&parsed.doc.text, import, &hit.name) else {
                continue;
            };
            found.push((
                index,
                token.offset,
                json!({
                    "uri": parsed.doc.uri,
                    "range": super::span_range(&parsed.doc.text, token, encoding),
                }),
            ));
        }
    }
}

/// The identifier token of the import's final path segment:
/// right after the recorded last-separator span (after the
/// `import` keyword for undotted paths), skipping whitespace.
/// `None` when the token there is not spelled `name`.
fn import_name_token(text: &str, import: &Import, name: &str) -> Option<asc_frontend::lexer::Span> {
    let segment_at = import
        .last_dot
        .map_or_else(|| import.span.end(), |dot| dot.end());
    let rest = text.get(segment_at..)?;
    let skipped = rest.len() - rest.trim_start().len();
    let start = segment_at + skipped;
    let token = &rest[skipped..];
    let mut end = 0;
    for (at, ch) in token.char_indices() {
        let valid = if at == 0 {
            ch.is_alphabetic() || ch == '_' || ch == '$'
        } else {
            ch.is_alphanumeric() || ch == '_' || ch == '$'
        };
        if !valid {
            break;
        }
        end = at + ch.len_utf8();
    }
    (end > 0 && &token[..end] == name).then_some(asc_frontend::lexer::Span {
        offset: start,
        len: end,
        line: 0,
        column: 0,
    })
}

/// Spans of identifier tokens in `text` spelled exactly `name`.
/// Identifiers start with a letter, `_`, or `$` and continue with
/// alphanumeric, `_`, or `$` (Unicode letters included).
fn identifier_spans(text: &str, name: &str) -> Vec<asc_frontend::lexer::Span> {
    let mut spans = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        if !(ch.is_alphabetic() || ch == '_' || ch == '$') {
            continue;
        }
        let mut end = start + ch.len_utf8();
        while let Some(&(at, next)) = iter.peek() {
            if next.is_alphanumeric() || next == '_' || next == '$' {
                iter.next();
                end = at + next.len_utf8();
            } else {
                break;
            }
        }
        if &text[start..end] == name {
            spans.push(asc_frontend::lexer::Span {
                offset: start,
                len: end - start,
                line: 0,
                column: 0,
            });
        }
    }
    spans
}
