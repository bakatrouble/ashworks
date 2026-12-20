//! `textDocument/hover`, `textDocument/definition`, and
//! `textDocument/references` for ActionScript documents.
//!
//! Hover, definition, and references share one lookup: the
//! cursor's position (in the negotiated encoding) becomes a
//! byte offset ([`crate::positions`]), every open `.as`
//! document is parsed into an `asc-frontend`
//! [`ash_asc_semantics::semantics::Resolver`], and
//! [`Resolver::symbol_at`](ash_asc_semantics::semantics::Resolver::symbol_at)
//! resolves the name through scope bindings, recorded uses,
//! and package tables. Unresolvable positions answer `null`.
//!
//! Hover renders the declaration's signature from its AST
//! node; definition returns its name-token range (possibly in
//! another open document); references ([`references`]) invert
//! the lookup over verified identifier tokens. External
//! symbols are not resolved: an unresolved import resolves to
//! the import statement itself. `documentSymbol`/
//! `workspace/symbol` ([`document_symbols`]) enumerate ASTs
//! directly; `completion` resolves its receiver through the
//! same lookup and lists members from those ASTs.

use ash_asc_parser::ast::{InterfaceMember, Program, Stmt, StmtKind};
use ash_asc_semantics::semantics::{BindingKind, Resolver, SymbolHit};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore, StoreProvider};
use crate::positions::{self, LspPosition, PositionEncoding};

mod completion;
mod decl;
mod document_symbols;
mod format;
mod hover;
mod references;
mod rename;
mod signature;

/// One parsed open ActionScript document.
struct Parsed<'a> {
    doc: &'a Document,
    program: Program,
}

/// Load every open `.as` document through the store provider
/// and build the resolver over them (URI order).
/// Documents that fail to parse are skipped; a request against
/// one therefore resolves to `null`.
fn build(docs: &DocumentStore) -> (Resolver, Vec<Parsed<'_>>) {
    let mut resolver = Resolver::new();
    let mut parsed = Vec::new();
    let provider = StoreProvider::new(docs);
    for doc in docs.values() {
        if doc.kind() != DocumentKind::ActionScript {
            continue;
        }
        if let Ok(Some(program)) = resolver.add_source_from_provider(&provider, &doc.path) {
            parsed.push(Parsed { doc, program });
        }
    }
    (resolver, parsed)
}

/// Resolve the symbol at `position` in `doc`, returning the hit
/// plus the parsed document that declares it.
fn lookup<'a>(
    doc: &Document,
    docs: &'a DocumentStore,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<(SymbolHit, Vec<Parsed<'a>>)> {
    let (_, hit, parsed) = lookup_with_resolver(doc, docs, position, encoding)?;
    Some((hit, parsed))
}

/// Like [`lookup`], but keeps the resolver: references verifies
/// every candidate occurrence against the same resolver that
/// produced the seed hit.
fn lookup_with_resolver<'a>(
    doc: &Document,
    docs: &'a DocumentStore,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<(Resolver, SymbolHit, Vec<Parsed<'a>>)> {
    if doc.kind() != DocumentKind::ActionScript {
        return None;
    }
    let offset = positions::position_to_offset(&doc.text, position, encoding)?;
    let (resolver, parsed) = build(docs);
    let hit = resolver.symbol_at(&doc.path, offset)?;
    if matches!(hit.kind, BindingKind::Builtin) || hit.span.len == 0 {
        return None;
    }
    // The declaring file must be among the parsed open documents.
    parsed.iter().find(|p| p.doc.path == hit.file)?;
    Some((resolver, hit, parsed))
}

/// The declaring parsed document for `hit`.
fn target<'a, 'b>(parsed: &'b [Parsed<'a>], hit: &SymbolHit) -> Option<&'b Parsed<'a>> {
    parsed.iter().find(|p| p.doc.path == hit.file)
}

/// LSP range of a declaration name span in `text`.
fn span_range(text: &str, span: ash_asc_parser::lexer::Span, encoding: PositionEncoding) -> Value {
    let start = positions::offset_to_position(text, span.offset, encoding);
    let end = positions::offset_to_position(text, span.end(), encoding);
    json!({
        "start": {"line": start.line, "character": start.character},
        "end": {"line": end.line, "character": end.character},
    })
}

/// `textDocument/definition`: the declaration location of the name
/// at the cursor, or `null` when nothing resolves there.
/// `textDocument/hover` (see [`hover::hover`]).
pub(crate) fn hover(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    hover::hover(doc, docs, swc, position, encoding)
}

pub(crate) fn definition(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (hit, parsed) = lookup(doc, docs, position, encoding)?;
    let target = target(&parsed, &hit)?;
    Some(json!({
        "uri": target.doc.uri,
        "range": span_range(&target.doc.text, hit.span, encoding),
    }))
}

/// `textDocument/references`: every verified occurrence of the
/// name at the cursor across the open documents, or `null` when
/// nothing resolves there (see [`references::references`]).
pub(crate) fn references(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    include_declaration: bool,
    encoding: PositionEncoding,
) -> Option<Value> {
    references::references(doc, docs, position, include_declaration, encoding)
}

/// `textDocument/documentSymbol`: the declaration outline of
/// `doc`, hierarchical or flat per `hierarchical` (see
/// [`document_symbols::document_symbols`]).
pub(crate) fn document_symbols(
    doc: &Document,
    hierarchical: bool,
    encoding: PositionEncoding,
) -> Option<Value> {
    document_symbols::document_symbols(doc, hierarchical, encoding)
}

/// `workspace/symbol`: flat symbols across the open documents
/// matching `params.query` (see
/// [`document_symbols::workspace_symbols`]); `None` (answered
/// `null`) when `query` is missing or not a string.
pub(crate) fn workspace_symbols(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let query = params.get("query").and_then(Value::as_str)?;
    Some(Value::Array(document_symbols::workspace_symbols(
        docs, query, encoding,
    )))
}

/// `textDocument/prepareRename` (see [`rename::prepare_rename`]);
/// `None` (answered `null`) when nothing renamable resolves
/// at the position.
pub(crate) fn prepare_rename(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (uri, position) = crate::documents::text_position(params)?;
    let doc = docs.get(&uri)?;
    rename::prepare_rename(doc, docs, position, encoding)
}

/// `textDocument/rename` (see [`rename::rename`]); `None`
/// (answered `null`) when `newName` is missing/not a string,
/// when it is not a single identifier, or when nothing
/// renamable resolves at the position.
pub(crate) fn rename(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let new_name = params.get("newName").and_then(Value::as_str)?;
    let (uri, position) = crate::documents::text_position(params)?;
    let doc = docs.get(&uri)?;
    rename::rename(doc, docs, position, new_name, encoding)
}

/// `textDocument/signatureHelp` (see [`signature::signature_help`]);
/// `None` (answered `null`) outside a resolvable call site or
/// when the params do not name an open document position.
pub(crate) fn signature_help(
    docs: &DocumentStore,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (uri, position) = crate::documents::text_position(params)?;
    let doc = docs.get(&uri)?;
    signature::signature_help(doc, docs, position, encoding)
}

/// `textDocument/completion` (see [`completion::completion`]);
/// `None` (answered `null`) when the params do not name an open
/// document position. The `context.triggerCharacter`, when
/// present, is passed through: a non-`"."` trigger at a member
/// position answers `null` there, while bare-name positions
/// complete regardless of trigger.
pub(crate) fn completion(
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    params: &Value,
    encoding: PositionEncoding,
) -> Option<Value> {
    let trigger = params
        .get("context")
        .and_then(|ctx| ctx.get("triggerCharacter"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let (uri, position) = crate::documents::text_position(params)?;
    let doc = docs.get(&uri)?;
    completion::completion(doc, docs, swc, position, encoding, trigger.as_deref())
}

/// Statement lists nested directly inside `stmt`.
fn child_stmts(stmt: &Stmt) -> Vec<&Stmt> {
    match &stmt.kind {
        StmtKind::Block(stmts) => stmts.iter().collect(),
        StmtKind::Class(c) => c.members.iter().collect(),
        StmtKind::Interface(i) => i
            .members
            .iter()
            .filter_map(|m| match m {
                InterfaceMember::Init(stmts) => Some(stmts),
                InterfaceMember::Method { .. } => None,
            })
            .flatten()
            .collect(),
        StmtKind::Function(f) => f
            .body
            .as_ref()
            .map_or_else(Vec::new, |body| body.iter().collect()),
        StmtKind::If {
            then_branch,
            else_branch,
            ..
        } => {
            let mut out = vec![then_branch.as_ref()];
            out.extend(else_branch.iter().map(AsRef::as_ref));
            out
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForIn { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Labeled { body, .. }
        | StmtKind::With { body, .. } => vec![body.as_ref()],
        StmtKind::Switch { cases, .. } => cases.iter().flat_map(|c| c.body.iter()).collect(),
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            let mut out = vec![body.as_ref()];
            out.extend(catches.iter().map(|c| c.body.as_ref()));
            out.extend(finally.iter().map(AsRef::as_ref));
            out
        }
        _ => Vec::new(),
    }
}
