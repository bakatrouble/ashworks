//! `textDocument/hover`: declaration signatures from the
//! shared resolver lookup, SWC import signatures, and the
//! SWC member-access fallback (see `super` module docs).

use ash_asc_parser::ast::Program;
use ash_asc_semantics::semantics::{BindingKind, SymbolHit};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{LspPosition, PositionEncoding};

use super::completion;
use super::decl::declaration_text;
use super::format::fallback;
use super::rename;
use super::{build, lookup, span_range, target};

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
pub(super) fn hover_resolved(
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
pub(super) fn swc_member_hover(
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
pub(super) fn swc_receiver_type(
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
