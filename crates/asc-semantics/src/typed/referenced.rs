//! Referenced-names census fact (emitter-fact residuals).
//!
//! The forward-reference census the driver matches against other
//! units' definitions is a purely syntactic name census: bare
//! identifiers, qualified names, and type-expression heads in full
//! and short form; metadata strings never appear (the parser drops
//! metadata). This visitor replicates the emitter's former
//! `refs::referenced_names` walk exactly — including its shapes
//! (bare `trace(...)` statements contribute nothing, anonymous
//! function bodies are not descended, interface members contribute
//! only their base types) — so the published set is identical by
//! construction; the long-form/short-form duplication in `ty` is
//! replicated, not "improved".

use ash_asc_parser::ast as A;
use ash_ids::QName;
use std::collections::HashSet;

use crate::semantics::Resolver;

impl Resolver {
    /// Every identifier-like name referenced by the collected
    /// programs, sorted and deduped (the [`crate::typed::Lowering`]
    /// `referenced` fact). Union over all added sources.
    #[must_use]
    pub(crate) fn referenced_names(&self) -> Vec<QName> {
        let mut out: HashSet<QName> = HashSet::new();
        for prog in &self.programs {
            census_program(prog, &mut out);
        }
        let mut names: Vec<QName> = out.into_iter().collect();
        names.sort_by_key(|q| (q.package.as_str().to_string(), q.name.as_str().to_string()));
        names
    }
}

fn census_program(prog: &A::Program, out: &mut HashSet<QName>) {
    for pkg in &prog.packages {
        for item in &pkg.items {
            match item {
                A::PackageItem::Import(_) => {}
                A::PackageItem::Stmt(s) => stmt(s, out),
            }
        }
    }
    for s in &prog.statements {
        stmt(s, out);
    }
}

fn ty(t: &A::TypeRef, out: &mut HashSet<QName>) {
    out.insert(QName::parse_any(&t.head()));
    if t.segment_count() > 1
        && let Some(short) = t.last_segment()
    {
        out.insert(QName::from_parts("", short.as_str()));
    }
    for a in t.args() {
        ty(a, out);
    }
}

fn sig(sig: &A::FunctionSig, out: &mut HashSet<QName>) {
    for p in &sig.params {
        if let Some(t) = &p.ty {
            ty(t, out);
        }
        if let Some(e) = &p.default {
            expr(e, out);
        }
    }
    if let Some(t) = &sig.return_type {
        ty(t, out);
    }
}

/// Whether `e` is a bare `trace(...)` call (callee is the plain
/// `trace` identifier, not a qualified/member access): the shape
/// the reference parser drops under `omit-trace-statements`
/// (mirrors `abc-emit`'s `is_bare_trace_call`).
fn is_bare_trace_call(e: &A::Expr) -> bool {
    if let A::ExprKind::Call { callee, .. } = &e.kind {
        matches!(&callee.kind, A::ExprKind::Ident(name) if name == "trace")
    } else {
        false
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "one match arm per statement shape mirroring the former emitter census walk"
)]
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive single-function walk keeps reference collection order obvious"
)]
fn stmt(s: &A::Stmt, out: &mut HashSet<QName>) {
    match &s.kind {
        A::StmtKind::Block(ss) => {
            for x in ss {
                stmt(x, out);
            }
        }
        // The reference parser drops a bare `trace(...)` statement with its
        // arguments, so nothing inside it is a reference.
        A::StmtKind::Expr(e) if is_bare_trace_call(e) => {}
        A::StmtKind::Expr(e)
        | A::StmtKind::Return { expr: Some(e), .. }
        | A::StmtKind::Throw(e)
        | A::StmtKind::DefaultXmlNamespace(e)
        | A::StmtKind::NamespaceDef { value: Some(e), .. } => {
            expr(e, out);
        }
        A::StmtKind::Var(v) => {
            for b in &v.bindings {
                if let Some(t) = &b.ty {
                    ty(t, out);
                }
                if let Some(e) = &b.init {
                    expr(e, out);
                }
            }
        }
        A::StmtKind::Function(f) => {
            sig(&f.sig, out);
            if let Some(body) = &f.body {
                for x in body {
                    stmt(x, out);
                }
            }
        }
        A::StmtKind::Class(c) => {
            if let Some(t) = &c.base {
                ty(t, out);
            }
            for t in &c.interfaces {
                ty(t, out);
            }
            for x in &c.members {
                stmt(x, out);
            }
        }
        A::StmtKind::Interface(i) => {
            for t in &i.bases {
                ty(t, out);
            }
        }
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr(cond, out);
            stmt(then_branch, out);
            if let Some(e) = else_branch {
                stmt(e, out);
            }
        }
        A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
            expr(cond, out);
            stmt(body, out);
        }
        A::StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(v)) => {
                    for b in &v.bindings {
                        if let Some(t) = &b.ty {
                            ty(t, out);
                        }
                        if let Some(e) = &b.init {
                            expr(e, out);
                        }
                    }
                }
                Some(A::ForInit::Expr(e)) => expr(e, out),
                None => {}
            }
            if let Some(c) = cond {
                expr(c, out);
            }
            if let Some(s) = step {
                expr(s, out);
            }
            stmt(body, out);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                A::ForInBinding::Var(v) => {
                    for b in &v.bindings {
                        if let Some(t) = &b.ty {
                            ty(t, out);
                        }
                        if let Some(e) = &b.init {
                            expr(e, out);
                        }
                    }
                }
                A::ForInBinding::Expr(e) => expr(e, out),
            }
            expr(target, out);
            stmt(body, out);
        }
        A::StmtKind::Switch { scrutinee, cases } => {
            expr(scrutinee, out);
            for c in cases {
                if let Some(v) = &c.value {
                    expr(v, out);
                }
                for x in &c.body {
                    stmt(x, out);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            stmt(body, out);
            for c in catches {
                if let Some(t) = &c.param.ty {
                    ty(t, out);
                }
                stmt(&c.body, out);
            }
            if let Some(f) = finally {
                stmt(f, out);
            }
        }
        A::StmtKind::SuperCall { args, .. } => {
            for a in args {
                expr(a, out);
            }
        }
        A::StmtKind::With { target, body } => {
            expr(target, out);
            stmt(body, out);
        }
        A::StmtKind::Labeled { body, .. } => stmt(body, out),
        _ => {}
    }
}

fn expr(e: &A::Expr, out: &mut HashSet<QName>) {
    match &e.kind {
        A::ExprKind::Ident(name) => {
            out.insert(QName::from_parts("", name.as_str()));
        }
        A::ExprKind::Array(items)
        | A::ExprKind::Paren(items)
        | A::ExprKind::Vector { items, .. } => {
            for x in items {
                expr(x, out);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, v) in fields {
                expr(v, out);
            }
        }
        A::ExprKind::Member { base, selector } => {
            expr(base, out);
            sel_exprs(selector, out);
        }
        A::ExprKind::Qualified(q) => qualified(q, out),
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            expr(callee, out);
            for a in args {
                expr(a, out);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            expr(target, out);
            expr(value, out);
        }
        A::ExprKind::Binary { left, right, .. } => {
            expr(left, out);
            expr(right, out);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand) => expr(operand, out),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            expr(cond, out);
            expr(then_branch, out);
            expr(else_branch, out);
        }
        A::ExprKind::As { value, ty: t }
        | A::ExprKind::Is { value, ty: t }
        | A::ExprKind::InstanceOf { value, ty: t } => {
            expr(value, out);
            ty(t, out);
        }
        A::ExprKind::Box(x) | A::ExprKind::ToObject(x) | A::ExprKind::Coerce { expr: x, .. } => {
            expr(x, out);
        }
        A::ExprKind::Xml { root, .. } => {
            for x in root.holes() {
                expr(x, out);
            }
        }
        _ => {}
    }
}

fn sel_exprs(sel: &A::Selector, out: &mut HashSet<QName>) {
    match &sel.kind {
        A::SelectorKind::Computed(e) => expr(e, out),
        A::SelectorKind::Qualified(q) => qualified(q, out),
        A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
            collect_selector_qnames(inner, out);
        }
        A::SelectorKind::Filter(es) => {
            for e in es {
                expr(e, out);
            }
        }
        A::SelectorKind::ApplyType(ts) => {
            for t in ts {
                ty(t, out);
            }
        }
        A::SelectorKind::Name(_) => {}
    }
}

fn collect_selector_qnames(sel: &A::SelectorKind, out: &mut HashSet<QName>) {
    match sel {
        A::SelectorKind::Computed(e) => expr(e, out),
        A::SelectorKind::Qualified(q) => qualified(q, out),
        A::SelectorKind::Descendants(next) | A::SelectorKind::NullCond(next) => {
            collect_selector_qnames(next, out);
        }
        A::SelectorKind::Filter(es) => {
            for e in es {
                expr(e, out);
            }
        }
        A::SelectorKind::ApplyType(ts) => {
            for t in ts {
                ty(t, out);
            }
        }
        A::SelectorKind::Name(_) => {}
    }
}

fn qualified(q: &A::Qualified, out: &mut HashSet<QName>) {
    if let Some(name) = &q.name {
        out.insert(QName::from_parts("", name.as_str()));
    }
    if let Some(x) = &q.qualifier {
        expr(x, out);
    }
    if let Some(k) = &q.computed {
        expr(k, out);
    }
}
