//! Identifier/type `textDocument/completion` (bare names) for
//! ActionScript documents.
//!
//! Member completion (`super`) covers `recv.typed…`; this
//! module covers the other two contexts the resolver's scope
//! enumeration (`Resolver::symbols_in_scope_at`, asc-frontend)
//! classifies: value positions (locals, parameters, bare class
//! members, imports, same-package and wildcard-imported names)
//! and type positions (classes/interfaces only).
//!
//! The cursor text is tried as written first; when no
//! declaration/use covers it there (an empty spot such as
//! `function m() { <cursor> }`), the dummy-identifier splice
//! from member completion is applied at the cursor and the
//! lookup retried — the spliced token is a real recorded use,
//! so contexts the splice cannot create (strings, comments,
//! declaration names, member names) still answer `null` through
//! the resolver's context, never through text patterns.
//!
//! Items carry `label`, `kind`, and `detail` (the hover
//! signature formatting), full list — prefix filtering is the
//! client's, as in member completion.

use ash_asc_semantics::semantics::{BindingKind, ScopeContext, SymbolHit};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentStore};

use super::super::Parsed;
use super::super::decl::declaration_text;
use super::super::format::fallback;
use super::{build_completion, splice_dummy};

/// `textDocument/completion` result at a non-member position;
/// `None` (answered `null`) when the resolver seeds no
/// value/type context there.
pub(super) fn completion(doc: &Document, docs: &DocumentStore, cursor: usize) -> Option<Value> {
    try_with(doc, docs, &doc.text, cursor)
        .or_else(|| try_with(doc, docs, &splice_dummy(&doc.text, cursor), cursor))
}

/// One completion attempt over `primary` (the cursor document's
/// text in this attempt; sibling documents keep their open text).
fn try_with(doc: &Document, docs: &DocumentStore, primary: &str, seed: usize) -> Option<Value> {
    let (resolver, parsed) = build_completion(docs, doc, primary);
    if !parsed.iter().any(|entry| entry.doc.uri == doc.uri) {
        return None;
    }
    let scope = resolver.symbols_in_scope_at(&doc.path, seed)?;
    let items: Vec<Value> = scope
        .symbols
        .iter()
        .filter(|hit| kind_offered(scope.context, &hit.kind))
        .map(|hit| item(hit, &parsed, doc, primary))
        .collect();
    match scope.context {
        ScopeContext::Value | ScopeContext::Type => Some(Value::Array(items)),
        ScopeContext::Declaration | ScopeContext::Member | ScopeContext::Other => None,
    }
}

/// Bare-name completion inside an MXML document's
/// `<fx:Script>`/`<mx:Script>` fragment: the fragment
/// containing `cursor` (the diagnostics scrape's bodies,
/// offsets tracked) parses as a script body and resolves
/// through a fragment-only `Resolver` — script-level
/// functions/variables, imports, and (inside a function) its
/// params/locals are offered exactly like `.as` value/type
/// positions. Member contexts (`recv.name`) answer `null`:
/// typing members inside a fragment needs the generated
/// component class, which editor-side analysis does not build
/// (the same boundary as fragment semantic diagnostics).
/// Cursors outside every fragment answer `null`.
pub(super) fn mxml_script_completion(doc: &Document, cursor: usize) -> Option<Value> {
    let bodies = crate::diagnostics::script_bodies(&doc.text);
    let (start, fragment) = bodies
        .iter()
        .find(|(at, body)| *at <= cursor && cursor <= at + body.len())?;
    let seed = cursor - *start;
    try_fragment(doc, fragment, seed)
        .or_else(|| try_fragment(doc, &splice_dummy(fragment, seed), seed))
}

/// One fragment completion attempt over `primary`.
fn try_fragment(doc: &Document, primary: &str, seed: usize) -> Option<Value> {
    let program = ash_asc_parser::parser::parse_script_body_all(primary).ok()?;
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.add_source(&doc.path, &program);
    let scope = resolver.symbols_in_scope_at(&doc.path, seed)?;
    let items: Vec<Value> = scope
        .symbols
        .iter()
        .filter(|hit| kind_offered(scope.context, &hit.kind))
        .map(|hit| {
            let detail = declaration_text(&program, primary, hit).unwrap_or_else(|| fallback(hit));
            json!({
                "label": hit.name,
                "kind": completion_kind(&hit.kind),
                "detail": detail,
            })
        })
        .collect();
    match scope.context {
        ScopeContext::Value | ScopeContext::Type => Some(Value::Array(items)),
        ScopeContext::Declaration | ScopeContext::Member | ScopeContext::Other => None,
    }
}

/// Whether `kind` is offered in `context`: every visible binding
/// at value positions, only types at type positions.
fn kind_offered(context: ScopeContext, kind: &BindingKind) -> bool {
    match context {
        ScopeContext::Value => true,
        // Import bindings count: an imported type whose target
        // is not an open document (e.g. an SWC type) still
        // names a type the user can write here.
        ScopeContext::Type => matches!(
            kind,
            BindingKind::Class | BindingKind::Interface | BindingKind::Import { .. }
        ),
        ScopeContext::Declaration | ScopeContext::Member | ScopeContext::Other => false,
    }
}

/// One `CompletionItem` for a scope hit.
fn item(hit: &SymbolHit, parsed: &[Parsed<'_>], cursor_doc: &Document, primary: &str) -> Value {
    let detail = declaration_in(parsed, hit, cursor_doc, primary).unwrap_or_else(|| fallback(hit));
    json!({
        "label": hit.name,
        "kind": completion_kind(&hit.kind),
        "detail": detail,
    })
}

/// Hover-shaped signature of `hit`'s declaration, sliced from
/// the declaring document (the cursor document's attempt text
/// when the hit declares there).
fn declaration_in(
    parsed: &[Parsed<'_>],
    hit: &SymbolHit,
    cursor_doc: &Document,
    primary: &str,
) -> Option<String> {
    let target = parsed.iter().find(|entry| entry.doc.path == hit.file)?;
    let text = if target.doc.uri == cursor_doc.uri {
        primary
    } else {
        &target.doc.text
    };
    declaration_text(&target.program, text, hit)
}

/// LSP `CompletionItemKind` for a binding kind.
fn completion_kind(kind: &BindingKind) -> u32 {
    match kind {
        BindingKind::Var | BindingKind::Param => 6,
        BindingKind::Const => 21,
        BindingKind::Function => 3,
        BindingKind::Class => 7,
        BindingKind::Interface => 8,
        BindingKind::Namespace | BindingKind::Import { .. } => 9,
        BindingKind::Builtin => 18,
    }
}
