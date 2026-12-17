//! `textDocument/completion` for ActionScript documents:
//! member completion after `.` here, bare-name completion at
//! other positions in [`identifier`].
//!
//! Boundary of what the resolver exposes for members:
//! `symbol_at` is a point lookup (one hit, with `declared_type`
//! for scope bindings); there is no public member enumeration
//! (`Resolver`'s tables are crate-private, and `finish`
//! consumes the resolver). So the member path resolves the
//! receiver through `symbol_at` and lists members by walking
//! the open documents' ASTs itself — the same walk
//! `documentSymbol` uses. Bare-name positions use the additive
//! `symbols_in_scope_at` enumeration instead (see
//! [`identifier`]).
//!
//! Completion is requested mid-typing, where the cursor
//! document is often unparseable (`u.` with nothing after the
//! dot). A dummy identifier is therefore spliced at the
//! cursor in a copy of that document before parsing; every
//! offset before the cursor is unchanged, so the receiver
//! token and all other documents resolve normally. The dummy
//! name is lengthened until absent from the text. The splice
//! repairs only the cursor spot: `parse_all` is all-or-nothing,
//! so any other unparseable spot in the cursor document (or a
//! sibling) still answers `null`.
//!
//! Receiver rule: the text before the cursor must end in
//! `.` plus an optional partial identifier, preceded by a
//! receiver chain of dotted identifiers (whitespace tolerated)
//! or `this`. The chain's last segment resolves via
//! `symbol_at` in the dummy-patched text:
//!
//! - `this` — the innermost enclosing class of the cursor
//!   (instance members);
//! - a class/interface hit — that type's static members
//!   (interface receivers list instance members: interfaces
//!   declare no static surface);
//! - a `var`/`const`/`param` hit with a declared (non-`*`)
//!   type naming an open-document type — its instance members.
//!
//! Anything else (untyped/dynamic receivers, builtins,
//! external types with no open declaring document, call/`new`
//! receivers, descendant `..`, no dot before the cursor)
//! answers `null`. A receiver that resolves to an open type
//! with no eligible members answers `[]`.
//!
//! Listing rule: own members in source order, then the base
//! chain, then implemented interfaces (cycle-guarded);
//! constructors are excluded, get/set collapse to one
//! property item per name, duplicates keep the most-derived
//! declaration. Static members list only for class-name
//! receivers, instance members only for instance/`this`
//! receivers. `private` members list only when the cursor is
//! inside the declaring class; other access modifiers are not
//! filtered in this slice. The full list for the context is
//! returned (labels carry no `textEdit`); prefix filtering is
//! the client's, per LSP.
//!
//! Non-member positions (bare identifiers at expression starts,
//! type names) are handled by [`identifier`]: the resolver's
//! `symbols_in_scope_at` enumeration classifies the position
//! (value/type/declaration/member/other) and lists the visible
//! bindings — member contexts the receiver rule above cannot
//! resolve, declaration names, and every other context answer
//! `null` there.

use std::collections::HashSet;

use asc_frontend::ast::Program;
use asc_frontend::lexer::Token;
use asc_frontend::semantics::{BindingKind, Resolver};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{self, LspPosition, PositionEncoding};

use super::Parsed;
use super::document_symbols::ranges::brace_end;

mod identifier;
mod types;

use types::{
    Member, TypeCand, collect_members, collect_types, find_by_name, qualified_package, short_name,
    type_key,
};

/// Placeholder spliced at the cursor; lengthened until absent.
const DUMMY: &str = "__flexLspCompletionDummy";

/// Receiver shape found before the cursor. `pub(super)` so
/// SWC member hover reuses the same text scan.
#[derive(Debug, Clone, Copy)]
pub(super) enum Receiver {
    /// `this` — the enclosing class is the receiver type.
    This,
    /// Byte offset of the chain's last identifier segment.
    Segment(usize),
}

/// `textDocument/completion` result; `None` (answered `null`)
/// outside a member or bare-name context — see module docs.
/// A present non-`"."` `trigger` answers `null` at member
/// positions (the slice-6 rule); bare-name positions complete
/// under any trigger (or none: manual invocation).
pub(crate) fn completion(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    position: LspPosition,
    encoding: PositionEncoding,
    trigger: Option<&str>,
) -> Option<Value> {
    if doc.kind() == DocumentKind::Mxml {
        // Bare-name completion inside `<fx:Script>` fragments
        // (member contexts there answer null — see
        // `identifier::mxml_script_completion`).
        let cursor = positions::position_to_offset(&doc.text, position, encoding)?;
        return identifier::mxml_script_completion(doc, cursor);
    }
    if doc.kind() != DocumentKind::ActionScript {
        return None;
    }
    let cursor = positions::position_to_offset(&doc.text, position, encoding)?;
    match member_receiver(&doc.text, cursor) {
        Some(receiver) if trigger.is_none_or(|t| t == ".") => {
            member_completion(doc, docs, swc, cursor, receiver)
        }
        Some(_) => None,
        None => identifier::completion(doc, docs, cursor),
    }
}

/// Member completion at `cursor` for the `receiver` found there.
fn member_completion(
    doc: &Document,
    docs: &DocumentStore,
    swc: &crate::swc::SwcIndex,
    cursor: usize,
    receiver: Receiver,
) -> Option<Value> {
    let modified = splice_dummy(&doc.text, cursor);
    let (resolver, parsed) = build_completion(docs, doc, &modified);
    let cursor_parsed = parsed.iter().find(|p| p.doc.uri == doc.uri)?;
    let tokens = asc_frontend::lexer::tokenize_all(&modified).0;
    let types = collect_types(&parsed);
    let enclosing = enclosing_type(&types, &doc.uri, &tokens, cursor);
    let (target, mode) = resolve_receiver(
        receiver,
        &resolver,
        doc,
        swc,
        &types,
        &cursor_parsed.program,
        enclosing,
    )?;
    match target {
        Target::Open(index) => {
            let mut members = Vec::new();
            let mut visited = HashSet::new();
            collect_members(index, &types, doc, &modified, &mut members, &mut visited);
            let enclosing_key = enclosing.map(|at| type_key(&types[at]));
            Some(Value::Array(items(members, mode, enclosing_key.as_ref())))
        }
        Target::Swc(dotted) => {
            let items: Vec<Value> = swc
                .members(&dotted, mode == Mode::Static)
                .iter()
                .map(|member| {
                    json!({
                        "label": member.name,
                        "kind": member.kind,
                        "detail": member.detail,
                    })
                })
                .collect();
            Some(Value::Array(items))
        }
    }
}

/// Where a receiver's members come from: an open-document type
/// or a configured SWC type (dotted name).
enum Target {
    Open(usize),
    Swc(String),
}

/// Whether members are listed for an instance or a class name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Instance,
    Static,
}

/// Parse every open `.as` document (the cursor document from
/// its dummy-patched text) into a resolver and parsed vec, in
/// URI order.
fn build_completion<'a>(
    docs: &'a DocumentStore,
    cursor_doc: &Document,
    modified: &str,
) -> (Resolver, Vec<Parsed<'a>>) {
    let mut resolver = Resolver::new();
    let mut parsed = Vec::new();
    for doc in docs.values() {
        if doc.kind() != DocumentKind::ActionScript {
            continue;
        }
        let text = if doc.uri == cursor_doc.uri {
            modified
        } else {
            &doc.text
        };
        if let Ok(program) = asc_frontend::parser::parse_all(text) {
            resolver.add_source(&doc.path, &program);
            parsed.push(Parsed { doc, program });
        }
    }
    (resolver, parsed)
}

/// `text` with a dummy identifier inserted at `cursor`.
/// `pub(super)` so sibling nav features (signature help) reuse
/// the same mid-typing repair.
pub(super) fn splice_dummy(text: &str, cursor: usize) -> String {
    let mut dummy = DUMMY.to_string();
    while text.contains(&dummy) {
        dummy.push('_');
    }
    let mut modified = String::with_capacity(text.len() + dummy.len());
    modified.push_str(&text[..cursor]);
    modified.push_str(&dummy);
    modified.push_str(&text[cursor..]);
    modified
}

fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_' || ch == '$'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

/// The receiver before the cursor, when the text ends in
/// `chain.` plus an optional partial identifier (see module
/// docs). `None` for descendant `..`, call/`new` receivers
/// (ending in `)`), and every non-member position.
pub(super) fn member_receiver(text: &str, cursor: usize) -> Option<Receiver> {
    let before = &text[..cursor];
    let mut at = skip_ws_back(before, before.len());
    // Partial identifier after the dot (may be empty).
    while at > 0 {
        let ch = before[..at].chars().next_back()?;
        if !is_ident_continue(ch) {
            break;
        }
        at -= ch.len_utf8();
    }
    at = skip_ws_back(before, at);
    // The dot itself (a second dot would be the `..` axis).
    if at == 0 || !before[..at].ends_with('.') {
        return None;
    }
    let dot = at - 1;
    if dot > 0 && before.as_bytes()[dot - 1] == b'.' {
        return None;
    }
    // Dotted identifier chain backwards from the dot.
    let mut segments: Vec<(usize, usize)> = Vec::new();
    let mut seg_end = skip_ws_back(before, dot);
    loop {
        let mut seg_start = seg_end;
        while seg_start > 0 {
            let ch = before[..seg_start].chars().next_back()?;
            if !is_ident_continue(ch) {
                break;
            }
            seg_start -= ch.len_utf8();
        }
        let first = before[seg_start..seg_end].chars().next()?;
        if seg_start == seg_end || !is_ident_start(first) {
            return None;
        }
        segments.push((seg_start, seg_end));
        let chained = skip_ws_back(before, seg_start);
        if chained > 0 && before[..chained].ends_with('.') {
            let prev_dot = chained - 1;
            if prev_dot > 0 && before.as_bytes()[prev_dot - 1] == b'.' {
                return None;
            }
            seg_end = skip_ws_back(before, prev_dot);
            continue;
        }
        break;
    }
    segments.reverse();
    if segments.len() == 1 && &before[segments[0].0..segments[0].1] == "this" {
        return Some(Receiver::This);
    }
    // The chain's last segment is the receiver token to resolve.
    segments.last().map(|(start, _)| Receiver::Segment(*start))
}

fn skip_ws_back(text: &str, mut at: usize) -> usize {
    while at > 0 {
        let ch = text[..at].chars().next_back().unwrap_or_default();
        if !ch.is_whitespace() {
            break;
        }
        at -= ch.len_utf8();
    }
    at
}

/// Index of the innermost type declared in `uri` whose token
/// brace range contains `cursor`.
fn enclosing_type(
    types: &[TypeCand<'_>],
    uri: &str,
    tokens: &[Token],
    cursor: usize,
) -> Option<usize> {
    types
        .iter()
        .enumerate()
        .filter(|(_, cand)| cand.doc.uri == uri)
        .filter(|(_, cand)| {
            cand.start() <= cursor
                && brace_end(tokens, cand.start()).is_none_or(|end| cursor <= end)
        })
        .max_by_key(|(_, cand)| cand.start())
        .map(|(index, _)| index)
}

/// The receiver's listing target: `(target, mode)`. Open
/// document types win; a type the index knows only from a
/// configured SWC resolves to [`Target::Swc`] (typed receivers
/// via their declared type, class names via imports or their
/// written name, imported names via the import path).
fn resolve_receiver(
    receiver: Receiver,
    resolver: &Resolver,
    doc: &Document,
    swc: &crate::swc::SwcIndex,
    types: &[TypeCand<'_>],
    cursor_program: &Program,
    enclosing: Option<usize>,
) -> Option<(Target, Mode)> {
    match receiver {
        Receiver::This => enclosing.map(|index| (Target::Open(index), Mode::Instance)),
        Receiver::Segment(offset) => {
            let hit = resolver.symbol_at(&doc.path, offset)?;
            let cursor_package = cursor_program
                .packages
                .first()
                .and_then(|package| package.name.as_deref());
            match &hit.kind {
                BindingKind::Class | BindingKind::Interface => {
                    let mode = if matches!(hit.kind, BindingKind::Interface) {
                        Mode::Instance
                    } else {
                        Mode::Static
                    };
                    let open = types
                        .iter()
                        .position(|cand| {
                            cand.doc.path == hit.file
                                && cand.name() == hit.name
                                && cand.name_span() == Some(hit.span)
                        })
                        .or_else(|| find_by_name(types, &hit.name, None, cursor_package));
                    match open {
                        Some(index) => Some((Target::Open(index), mode)),
                        None => swc_target(&hit.name, cursor_program, swc)
                            .map(|d| (Target::Swc(d), mode)),
                    }
                }
                BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                    let declared = hit.declared_type.as_deref()?;
                    if declared == "*" || declared == "void" {
                        return None;
                    }
                    match find_by_name(
                        types,
                        short_name(declared),
                        qualified_package(declared),
                        cursor_package,
                    ) {
                        Some(index) => Some((Target::Open(index), Mode::Instance)),
                        None => swc_target(declared, cursor_program, swc)
                            .map(|d| (Target::Swc(d), Mode::Instance)),
                    }
                }
                BindingKind::Import { path, .. } => {
                    let dotted = path.replace(':', ".");
                    swc.has_type(&dotted)
                        .then_some((Target::Swc(dotted), Mode::Static))
                }
                _ => None,
            }
        }
    }
}

/// First SWC-known dotted candidate for a written type name.
fn swc_target(
    written: &str,
    cursor_program: &Program,
    swc: &crate::swc::SwcIndex,
) -> Option<String> {
    crate::swc::type_candidates(written, cursor_program)
        .into_iter()
        .find(|dotted| swc.has_type(dotted))
}

/// Filter collected members by mode/access, dedupe by name
/// (most-derived first), and shape `CompletionItem[]`.
fn items(members: Vec<Member>, mode: Mode, enclosing: Option<&(String, String)>) -> Vec<Value> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for member in members {
        let mode_ok = member.is_static == (mode == Mode::Static);
        if !mode_ok || (member.is_private && enclosing != Some(&member.declaring)) {
            continue;
        }
        if !seen.insert(member.name.clone()) {
            continue;
        }
        out.push(json!({
            "label": member.name,
            "kind": member.kind,
            "detail": member.detail,
        }));
    }
    out
}
