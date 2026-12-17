//! `textDocument/signatureHelp` for ActionScript documents.
//!
//! The cursor must sit inside a call's argument list (after
//! the callee, at or before the closing span): the innermost
//! enclosing `Call`/`New` expression in the cursor document
//! is the site, found by walking the parsed AST — expressions
//! nested in statements, defaults, and function literals
//! included. The callee name resolves through the same
//! `Resolver::symbol_at` lookup hover uses (bare calls, typed
//! receiver methods, class-name calls), and the signature is
//! the hover rendering of that declaration: explicit
//! constructors for `new C(…)`, the implicit parameterless
//! constructor when a class declares none.
//!
//! `activeParameter` is the argument whose span contains the
//! cursor (inclusive ends, like `symbol_at`), else the count
//! of arguments ending before it; clamped to the last declared
//! parameter unless the signature ends in `...rest`.
//!
//! Mid-typing text is often unparseable at the cursor
//! (`foo(<cursor>)` with a trailing comma), so the lookup
//! tries the text as written, then the dummy-splice repair
//! from completion — the spliced argument is the active one.
//!
//! Everything else answers `null`: cursors outside any call,
//! callees that resolve to builtins or to values with no
//! inspectable signature (a `Function`-typed variable with no
//! literal initializer), `super(…)` calls, interfaces used as
//! constructors, unparseable documents, MXML, and malformed
//! params. No signature is ever synthesized from a name alone.

use asc_frontend::ast::{
    Expr, ExprKind, ForInBinding, ForInit, FunctionSig, Program, SelectorKind, Stmt,
};
use asc_frontend::lexer::Span;
use asc_frontend::semantics::{BindingKind, Resolver, SymbolHit};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{self, LspPosition, PositionEncoding};

use super::Parsed;
use super::completion::splice_dummy;
use super::format::{attrs_prefix, format_function, format_param, format_params, format_return};
use super::{Decl, child_stmts, find_decl};

/// One call/`new` site enclosing the cursor.
struct CallSite<'a> {
    callee: &'a Expr,
    args: Vec<Span>,
    is_new: bool,
    len: usize,
}

/// Resolved signature to render.
struct Sig {
    label: String,
    params: Vec<String>,
    last_rest: bool,
}

/// `textDocument/signatureHelp` result, or `None` (answered
/// `null`) outside a resolvable call site (see module docs).
pub(crate) fn signature_help(
    doc: &Document,
    docs: &DocumentStore,
    position: LspPosition,
    encoding: PositionEncoding,
) -> Option<Value> {
    if doc.kind() != DocumentKind::ActionScript {
        return None;
    }
    let cursor = positions::position_to_offset(&doc.text, position, encoding)?;
    attempt(doc, docs, &doc.text, cursor)
        .or_else(|| attempt(doc, docs, &splice_dummy(&doc.text, cursor), cursor))
}

/// One attempt over `primary` (cursor document text in this
/// attempt; siblings keep their open text).
fn attempt(doc: &Document, docs: &DocumentStore, primary: &str, cursor: usize) -> Option<Value> {
    let (resolver, parsed) = build(docs, doc, primary);
    let cursor_parsed = parsed.iter().find(|entry| entry.doc.uri == doc.uri)?;
    let mut sites = Vec::new();
    collect_calls(&cursor_parsed.program, cursor, &mut sites);
    let site = sites.into_iter().min_by_key(|site| site.len)?;
    let hit = resolve_hit(&resolver, &doc.path, site.callee)?;
    let sig = signature_of(&hit, &parsed, doc, primary, site.is_new)?;
    let active = active_parameter(&site, &sig, cursor);
    Some(json!({
        "signatures": [{
            "label": sig.label,
            "parameters": sig
                .params
                .iter()
                .map(|label| json!({"label": label}))
                .collect::<Vec<_>>(),
        }],
        "activeSignature": 0,
        "activeParameter": active,
    }))
}

/// Parse every open `.as` document (cursor document from
/// `primary`) into a resolver and parsed vec, in URI order.
fn build<'a>(
    docs: &'a DocumentStore,
    cursor_doc: &Document,
    primary: &str,
) -> (Resolver, Vec<Parsed<'a>>) {
    let mut resolver = Resolver::new();
    let mut parsed = Vec::new();
    for doc in docs.values() {
        if doc.kind() != DocumentKind::ActionScript {
            continue;
        }
        let text = if doc.uri == cursor_doc.uri {
            primary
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

/// Index of the argument at `cursor` (see module docs).
fn active_parameter(site: &CallSite<'_>, sig: &Sig, cursor: usize) -> usize {
    let active = site
        .args
        .iter()
        .position(|arg| arg.offset <= cursor && cursor <= arg.end())
        .unwrap_or_else(|| {
            // No argument span covers the cursor (right after
            // `(` or a trailing comma the parser recovered
            // from): every argument ending before it counts.
            site.args.iter().filter(|arg| arg.end() < cursor).count()
        });
    if sig.params.is_empty() {
        0
    } else if sig.last_rest {
        active
    } else {
        active.min(sig.params.len() - 1)
    }
}

/// Resolve the callee expression to its declaration hit: the
/// name token's end segment first (member names), then the
/// callee span start. Builtins never resolve to a signature.
fn resolve_hit(resolver: &Resolver, path: &str, callee: &Expr) -> Option<SymbolHit> {
    let mut offsets: Vec<usize> = Vec::new();
    if let Some(name) = callee_name(callee)
        && callee.span.len >= name.len()
    {
        offsets.push(callee.span.end() - name.len());
    }
    if !offsets.contains(&callee.span.offset) {
        offsets.push(callee.span.offset);
    }
    offsets
        .into_iter()
        .find_map(|off| resolver.symbol_at(path, off))
        .filter(|hit| !matches!(hit.kind, BindingKind::Builtin))
}

/// The written name of a callee shape, when it has one.
fn callee_name(callee: &Expr) -> Option<&str> {
    match &callee.kind {
        ExprKind::Ident(name) => Some(name),
        ExprKind::Member { selector, .. } => match &selector.kind {
            SelectorKind::Name(name) => Some(name),
            _ => None,
        },
        ExprKind::Qualified(q) => q.name.as_deref(),
        _ => None,
    }
}

/// Signature of `hit`'s declaration (see module docs).
/// A `new` site only signatures a class hit (its constructor).
fn signature_of(
    hit: &SymbolHit,
    parsed: &[Parsed<'_>],
    cursor_doc: &Document,
    primary: &str,
    is_new: bool,
) -> Option<Sig> {
    if is_new && !matches!(hit.kind, BindingKind::Class) {
        return None;
    }
    let target = parsed.iter().find(|entry| entry.doc.path == hit.file)?;
    let text = if target.doc.uri == cursor_doc.uri {
        primary
    } else {
        &target.doc.text
    };
    match find_decl(&target.program, hit.span)? {
        Decl::Function(f) => Some(sig_of(&f.sig, text, format_function(f, text))),
        Decl::Method { attrs, name, sig } => Some(sig_of(
            sig,
            text,
            format!(
                "{}function {}({}){}",
                attrs_prefix(attrs),
                name,
                format_params(sig, text),
                format_return(sig)
            ),
        )),
        Decl::Class(c) => match c.members.iter().find_map(|member| match member {
            Stmt::Function(f)
                if f.name.as_deref() == Some(c.name.as_str()) && !f.is_getter && !f.is_setter =>
            {
                Some(f)
            }
            _ => None,
        }) {
            Some(f) => Some(sig_of(&f.sig, text, format_function(f, text))),
            None => Some(Sig {
                label: format!("{}()", c.name),
                params: Vec::new(),
                last_rest: false,
            }),
        },
        Decl::Var(v, b) => {
            let ExprKind::Function(f) = &b.init.as_ref()?.kind else {
                return None;
            };
            Some(sig_of(
                &f.sig,
                text,
                format!(
                    "{}function {}({}){}",
                    attrs_prefix(&v.attrs),
                    b.name,
                    format_params(&f.sig, text),
                    format_return(&f.sig)
                ),
            ))
        }
        Decl::Param(p) => {
            let ExprKind::Function(f) = &p.default.as_ref()?.kind else {
                return None;
            };
            Some(sig_of(
                &f.sig,
                text,
                format!(
                    "function {}({}){}",
                    p.name,
                    format_params(&f.sig, text),
                    format_return(&f.sig)
                ),
            ))
        }
        Decl::Interface(_) | Decl::Namespace(..) => None,
    }
}

/// Parameters/rest flag of a signature built from `sig`.
fn sig_of(sig: &FunctionSig, text: &str, label: String) -> Sig {
    Sig {
        label,
        params: sig.params.iter().map(|p| format_param(p, text)).collect(),
        last_rest: sig.params.last().is_some_and(|p| p.rest),
    }
}

/// Every call/`new` site whose span contains `cursor` at or
/// after the callee end, in walk order.
fn collect_calls<'a>(program: &'a Program, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    for package in &program.packages {
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                walk_stmt(stmt, cursor, out);
            }
        }
    }
    for stmt in &program.statements {
        walk_stmt(stmt, cursor, out);
    }
}

fn walk_stmt<'a>(stmt: &'a Stmt, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    for expr in stmt_exprs(stmt) {
        walk_expr(expr, cursor, out);
    }
    for child in child_stmts(stmt) {
        walk_stmt(child, cursor, out);
    }
}

/// Expressions attached directly to `stmt` (nested statement
/// lists are walked separately via `child_stmts`).
fn stmt_exprs<'a>(stmt: &'a Stmt) -> Vec<&'a Expr> {
    let mut out = Vec::new();
    let mut push_var = |v: &'a asc_frontend::ast::VarDef| {
        out.extend(v.bindings.iter().filter_map(|b| b.init.as_ref()));
    };
    match stmt {
        Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::DefaultXmlNamespace(expr) => {
            out.push(expr);
        }
        Stmt::Var(v) => push_var(v),
        Stmt::Function(f) => {
            out.extend(f.sig.params.iter().filter_map(|p| p.default.as_ref()));
        }
        Stmt::If { cond, .. } | Stmt::While { cond, .. } | Stmt::DoWhile { cond, .. } => {
            out.push(cond);
        }
        Stmt::For {
            init, cond, step, ..
        } => {
            match init {
                Some(ForInit::Var(v)) => push_var(v),
                Some(ForInit::Expr(e)) => out.push(e),
                None => {}
            }
            out.extend(cond.iter());
            out.extend(step.iter());
        }
        Stmt::ForIn {
            binding, target, ..
        } => {
            match binding {
                ForInBinding::Var(v) => push_var(v),
                ForInBinding::Expr(e) => out.push(e),
            }
            out.push(target);
        }
        Stmt::Switch { scrutinee, cases } => {
            out.push(scrutinee);
            out.extend(cases.iter().filter_map(|case| case.value.as_ref()));
        }
        Stmt::Return { expr, .. } => out.extend(expr.iter()),
        Stmt::With { target, .. } => out.push(target),
        Stmt::SuperCall { args, .. } => out.extend(args.iter()),
        Stmt::NamespaceDef { value, .. } => out.extend(value.iter()),
        _ => {}
    }
    out
}

fn walk_expr<'a>(expr: &'a Expr, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match &expr.kind {
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            if expr.span.offset <= cursor
                && cursor <= expr.span.end()
                && callee.span.end() <= cursor
            {
                out.push(CallSite {
                    callee,
                    args: args.iter().map(|arg| arg.span).collect(),
                    is_new: matches!(expr.kind, ExprKind::New { .. }),
                    len: expr.span.len,
                });
            }
            walk_expr(callee, cursor, out);
            for arg in args {
                walk_expr(arg, cursor, out);
            }
        }
        ExprKind::Function(f) => {
            for param in &f.sig.params {
                if let Some(default) = &param.default {
                    walk_expr(default, cursor, out);
                }
            }
            if let Some(body) = &f.body {
                for stmt in body {
                    walk_stmt(stmt, cursor, out);
                }
            }
        }
        _ => walk_children(expr, cursor, out),
    }
}

/// Child expressions of every non-call expression shape.
fn walk_children<'a>(expr: &'a Expr, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match &expr.kind {
        ExprKind::Member { base, selector } => {
            walk_expr(base, cursor, out);
            walk_selector(&selector.kind, cursor, out);
        }
        ExprKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                walk_expr(qualifier, cursor, out);
            }
            if let Some(computed) = &q.computed {
                walk_expr(computed, cursor, out);
            }
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, cursor, out);
            walk_expr(right, cursor, out);
        }
        ExprKind::Assign { target, value, .. } => {
            walk_expr(target, cursor, out);
            walk_expr(value, cursor, out);
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. }
        | ExprKind::Unary { operand: value, .. }
        | ExprKind::Delete(value)
        | ExprKind::Void(value)
        | ExprKind::Box(value)
        | ExprKind::Coerce { expr: value, .. }
        | ExprKind::ToObject(value) => walk_expr(value, cursor, out),
        ExprKind::Paren(inner) | ExprKind::Array(inner) => {
            for e in inner {
                walk_expr(e, cursor, out);
            }
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                walk_expr(value, cursor, out);
            }
        }
        ExprKind::Vector { items, .. } => {
            for e in items {
                walk_expr(e, cursor, out);
            }
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let asc_frontend::ast::XmlPart::Expr(e) = part {
                    walk_expr(e, cursor, out);
                }
            }
        }
        ExprKind::Iterator(iter) => {
            walk_expr(&iter.object, cursor, out);
            walk_expr(&iter.index, cursor, out);
        }
        _ => {}
    }
}

fn walk_selector<'a>(selector: &'a SelectorKind, cursor: usize, out: &mut Vec<CallSite<'a>>) {
    match selector {
        SelectorKind::Computed(e) => walk_expr(e, cursor, out),
        SelectorKind::Qualified(q) => {
            if let Some(qualifier) = &q.qualifier {
                walk_expr(qualifier, cursor, out);
            }
            if let Some(computed) = &q.computed {
                walk_expr(computed, cursor, out);
            }
        }
        SelectorKind::Descendants(inner) => walk_selector(inner, cursor, out),
        SelectorKind::Filter(exprs) => {
            for e in exprs {
                walk_expr(e, cursor, out);
            }
        }
        SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
    }
}
