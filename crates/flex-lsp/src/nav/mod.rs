//! `textDocument/hover`, `textDocument/definition`, and
//! `textDocument/references` for ActionScript documents.
//!
//! Hover, definition, and references share one lookup: the
//! cursor's position (in the negotiated encoding) becomes a
//! byte offset ([`crate::positions`]), every open `.as`
//! document is parsed into an `asc-frontend`
//! [`asc_frontend::semantics::Resolver`], and
//! [`Resolver::symbol_at`](asc_frontend::semantics::Resolver::symbol_at)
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

use asc_frontend::ast::{
    ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, PackageItem, Param, Program,
    Stmt, VarBinding, VarDef,
};
use asc_frontend::semantics::{BindingKind, Resolver, SymbolHit};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{self, LspPosition, PositionEncoding};

mod completion;
mod document_symbols;
mod format;
mod references;
mod rename;
mod signature;

use format::{
    attrs_prefix, fallback, format_class, format_function, format_interface, format_param,
    format_params, format_return, source_slice,
};

/// One parsed open ActionScript document.
struct Parsed<'a> {
    doc: &'a Document,
    program: Program,
}

/// Parse every open `.as` document and build the resolver over
/// them (URI order). Documents that fail to parse are skipped;
/// a request against one therefore resolves to `null`.
fn build(docs: &DocumentStore) -> (Resolver, Vec<Parsed<'_>>) {
    let mut resolver = Resolver::new();
    let mut parsed = Vec::new();
    for doc in docs.values() {
        if doc.kind() != DocumentKind::ActionScript {
            continue;
        }
        if let Ok(program) = asc_frontend::parser::parse_all(&doc.text) {
            resolver.add_source(&doc.path, &program);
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
fn span_range(text: &str, span: asc_frontend::lexer::Span, encoding: PositionEncoding) -> Value {
    let start = positions::offset_to_position(text, span.offset, encoding);
    let end = positions::offset_to_position(text, span.end(), encoding);
    json!({
        "start": {"line": start.line, "character": start.character},
        "end": {"line": end.line, "character": end.character},
    })
}

/// `textDocument/hover`: the declaration signature at the cursor,
/// or `null` when nothing resolves there. External imports
/// with a configured SWC signature render from the SWC tables;
/// member accesses on SWC-typed receivers that the resolver
/// cannot resolve fall back to the SWC member tables.
pub(crate) fn hover(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    if let Some(value) = hover_resolved(doc, docs, swc, position, encoding) {
        return Some(value);
    }
    swc_member_hover(doc, docs, swc, position, encoding)
}

/// Hover for a cursor the resolver resolves (open-document
/// declarations and import bindings).
fn hover_resolved(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    let (hit, parsed) = lookup(doc, docs, position, encoding)?;
    let target = target(&parsed, &hit)?;
    let signature = match &hit.kind {
        BindingKind::Import { path, .. } => swc.class_signature(path).unwrap_or_else(|| {
            declaration_text(&target.program, &target.doc.text, &hit)
                .unwrap_or_else(|| fallback(&hit))
        }),
        _ => declaration_text(&target.program, &target.doc.text, &hit)
            .unwrap_or_else(|| fallback(&hit)),
    };
    Some(json!({
        "contents": {
            "kind": "markdown",
            "value": format!("```actionscript\n{signature}\n```"),
        },
        "range": span_range(&target.doc.text, hit.span, encoding),
    }))
}

/// Hover for a member name on an SWC-typed receiver
/// (`w.area` where `w: Widget` and `Widget` lives only in a
/// configured SWC). The receiver segment resolves through the
/// same resolver lookup member completion uses; `this.`
/// receivers and every non-SWC receiver answer `null` here
/// (the resolver path above already handled what it can).
fn swc_member_hover(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    if swc.is_empty() || doc.kind() != DocumentKind::ActionScript {
        return None;
    }
    let token = rename::token_at(&doc.text, position, encoding)?;
    let member_name = &doc.text[token.offset..token.end()];
    let completion::Receiver::Segment(segment) =
        completion::member_receiver(&doc.text, token.end())?
    else {
        return None;
    };
    let (resolver, parsed) = build(docs);
    let cursor_parsed = parsed.iter().find(|entry| entry.doc.uri == doc.uri)?;
    let hit = resolver.symbol_at(&doc.path, segment)?;
    let dotted = swc_receiver_type(&hit, &cursor_parsed.program, swc)?;
    let member = swc.member(&dotted, member_name)?;
    Some(json!({
        "contents": {
            "kind": "markdown",
            "value": format!("```actionscript\n{}\n```", member.detail),
        },
        "range": span_range(&doc.text, token, encoding),
    }))
}

/// Dotted SWC type of a receiver hit, when the index knows it.
fn swc_receiver_type(
    hit: &SymbolHit,
    program: &Program,
    swc: &crate::swc::SwcIndex,
) -> Option<String> {
    let candidates = match &hit.kind {
        BindingKind::Var | BindingKind::Const | BindingKind::Param => {
            crate::swc::type_candidates(hit.declared_type.as_deref()?, program)
        }
        BindingKind::Class | BindingKind::Interface => {
            crate::swc::type_candidates(&hit.name, program)
        }
        BindingKind::Import { path, .. } => vec![path.replace(':', ".")],
        _ => return None,
    };
    candidates.into_iter().find(|dotted| swc.has_type(dotted))
}

/// `textDocument/definition`: the declaration location of the name
/// at the cursor, or `null` when nothing resolves there.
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

/// Signature text from the AST declaration whose name span equals
/// the hit's span, formatted from its real fields (defaults and
/// initializers are sliced from the source text). `None` when no
/// declaration carries that name span.
fn declaration_text(program: &Program, text: &str, hit: &SymbolHit) -> Option<String> {
    let span = hit.span;
    find_decl(program, span).map(|decl| match decl {
        Decl::Function(f) => format_function(f, text),
        Decl::Class(c) => format_class(c),
        Decl::Interface(i) => format_interface(i),
        Decl::Method { attrs, name, sig } => {
            format!(
                "{}function {}({}){}",
                attrs_prefix(attrs),
                name,
                format_params(sig, text),
                format_return(sig)
            )
        }
        Decl::Var(v, b) => {
            let head = if v.is_const { "const" } else { "var" };
            let ty =
                b.ty.as_ref()
                    .map_or_else(String::new, |t| format!(": {}", t.qualified()));
            let init = b
                .init
                .as_ref()
                .and_then(|e| source_slice(text, e.span))
                .map_or_else(String::new, |s| format!(" = {s}"));
            format!("{}{} {}{ty}{init}", attrs_prefix(&v.attrs), head, b.name)
        }
        Decl::Param(p) => format_param(p, text),
        Decl::Namespace(attrs, name) => {
            format!("{attrs}namespace {name}", attrs = attrs_prefix(attrs))
        }
    })
}

/// A declaration found by its name-token span.
enum Decl<'a> {
    Function(&'a FunctionDef),
    Class(&'a ClassDef),
    Interface(&'a InterfaceDef),
    Method {
        attrs: &'a [String],
        name: &'a str,
        sig: &'a FunctionSig,
    },
    Var(&'a VarDef, &'a VarBinding),
    Param(&'a Param),
    Namespace(&'a [String], &'a str),
}

/// Find the declaration whose name span is `span`, descending
/// statement nesting (package items, blocks, bodies, members).
/// Expression-nested declarations are not descended into.
fn find_decl(program: &Program, span: asc_frontend::lexer::Span) -> Option<Decl<'_>> {
    for package in &program.packages {
        for item in &package.items {
            if let PackageItem::Stmt(stmt) = item
                && let Some(found) = find_decl_in_stmt(stmt, span)
            {
                return Some(found);
            }
        }
    }
    program
        .statements
        .iter()
        .find_map(|stmt| find_decl_in_stmt(stmt, span))
}

fn find_decl_in_stmt(stmt: &Stmt, span: asc_frontend::lexer::Span) -> Option<Decl<'_>> {
    match stmt {
        Stmt::Class(c) if c.name_span == Some(span) => return Some(Decl::Class(c)),
        Stmt::Interface(i) if i.name_span == Some(span) => return Some(Decl::Interface(i)),
        Stmt::Function(f) => {
            if f.name_span == Some(span) {
                return Some(Decl::Function(f));
            }
            if let Some(p) = f.sig.params.iter().find(|p| p.span == span) {
                return Some(Decl::Param(p));
            }
        }
        Stmt::Var(v) => {
            if let Some(b) = v.bindings.iter().find(|b| b.span == span) {
                return Some(Decl::Var(v, b));
            }
        }
        Stmt::NamespaceDef {
            attrs,
            name,
            name_span,
            ..
        } if *name_span == Some(span) => {
            return Some(Decl::Namespace(attrs, name));
        }
        Stmt::Interface(i) => {
            for m in &i.members {
                if let InterfaceMember::Method {
                    attrs,
                    name: Some(name),
                    name_span: Some(name_span),
                    sig,
                    ..
                } = m
                    && *name_span == span
                {
                    return Some(Decl::Method { attrs, name, sig });
                }
                if let InterfaceMember::Method { sig, .. } = m
                    && let Some(p) = sig.params.iter().find(|p| p.span == span)
                {
                    return Some(Decl::Param(p));
                }
            }
        }
        _ => {}
    }
    for child in child_stmts(stmt) {
        if let Some(found) = find_decl_in_stmt(child, span) {
            return Some(found);
        }
    }
    None
}

/// Statement lists nested directly inside `stmt`.
fn child_stmts(stmt: &Stmt) -> Vec<&Stmt> {
    match stmt {
        Stmt::Block(stmts) => stmts.iter().collect(),
        Stmt::Class(c) => c.members.iter().collect(),
        Stmt::Interface(i) => i
            .members
            .iter()
            .filter_map(|m| match m {
                InterfaceMember::Init(stmts) => Some(stmts),
                InterfaceMember::Method { .. } => None,
            })
            .flatten()
            .collect(),
        Stmt::Function(f) => f
            .body
            .as_ref()
            .map_or_else(Vec::new, |body| body.iter().collect()),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            let mut out = vec![then_branch.as_ref()];
            out.extend(else_branch.iter().map(AsRef::as_ref));
            out
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::ForIn { body, .. }
        | Stmt::For { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::With { body, .. } => vec![body.as_ref()],
        Stmt::Switch { cases, .. } => cases.iter().flat_map(|c| c.body.iter()).collect(),
        Stmt::Try {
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
