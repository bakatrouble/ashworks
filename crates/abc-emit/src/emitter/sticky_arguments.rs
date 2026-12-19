//! Programmatic-generation `arguments` stickiness (MXML document
//! units only).
//!
//! The reference MXML generator builds function nodes
//! programmatically on one shared `NodeFactory`
//! (`ImplementationGenerator.java` `generateClassDefinition` order;
//! support bodies via `ValueInitializer.java:1099-1103`), whose
//! `has_arguments` flag is set by any `arguments` identifier
//! (`NodeFactory.java:900-903,915-918,1816-1819`) and read by every
//! later `functionCommon` capture (`NodeFactory.java:823`) without
//! ever being reset (`As3Compiler.cleanNodeFactory` does not clear
//! it, `As3Compiler.java:979-987`). Functions constructed after the
//! first `arguments` identifier anywhere thus carry
//! `METHOD_Arguments` — and the explicit `arguments` slot
//! (`FlowAnalyzer.java:2375-2383`, `CodeGenerator.java:3747-3751`) —
//! even when their own bodies never mention it. Pure-AS3 text
//! compiles take the `Parser.parseFunctionCommon` path instead,
//! which saves/restores the flag per function
//! (`Parser.java:1666-1715`), so the driver gates this pre-pass on
//! AST-built document units (the `mxml_document` emission knob).
//!
//! Construction order here is the unit's source order: class
//! members in declaration order (constructor, accessors, scripts,
//! supporting definitions, styles init), then rewrite-appended
//! generated members at the end of each class — the same relative
//! order as the reference generator plus its second-pass evaluators
//! (`BindableSecondPassEvaluator`, `SkinPartEvaluator`). A nested
//! function's body does not leak into its enclosing function
//! (the parser save/restore above, applied to fragment-parsed
//! nested functions); identifiers in the enclosing body before the
//! nested function do count for it.

use std::collections::HashMap;

use asc_parser::ast as A;

/// Clone-stable identity for one function definition: emission
/// clones `FunctionDef`s (class-member split, body clones for
/// nested pre-builds), but clones preserve the parse span, and
/// distinct definitions in one parse carry distinct spans.
type StickyKey = (usize, u32, u32, String, bool, bool);

type StickyMap = HashMap<StickyKey, bool>;

fn sticky_key(f: &A::FunctionDef) -> StickyKey {
    (
        f.span.offset,
        f.span.line,
        f.span.column,
        f.name.clone().unwrap_or_default(),
        f.is_getter,
        f.is_setter,
    )
}

impl super::Emitter<'_> {
    /// AST-built MXML document generation: apply the shared
    /// `NodeFactory.has_arguments` stickiness described at module
    /// level. Off for text-compiled units (per-function flags).
    pub fn set_programmatic_generation(&mut self, on: bool) {
        self.programmatic_generation = on;
    }

    /// Precomputed `NEED_ARGUMENTS` verdict for `f` under
    /// programmatic generation (`false` for unmapped functions).
    pub(super) fn sticky_flag(&self, f: &A::FunctionDef) -> bool {
        self.sticky_arguments
            .get(&sticky_key(f))
            .copied()
            .unwrap_or(false)
    }

    pub(super) fn compute_sticky_arguments(&mut self, prog: &A::Program) {
        if !self.programmatic_generation {
            return;
        }
        let mut map: StickyMap = HashMap::new();
        let mut sticky = false;
        for pkg in &prog.packages {
            for item in &pkg.items {
                if let A::PackageItem::Stmt(s) = item {
                    sticky = walk_top_stmt(s, sticky, &mut map);
                }
            }
        }
        for s in &prog.statements {
            sticky = walk_top_stmt(s, sticky, &mut map);
        }
        self.sticky_arguments = map;
    }
}

fn walk_top_stmt(s: &A::Stmt, sticky: bool, map: &mut StickyMap) -> bool {
    match &s.kind {
        A::StmtKind::Class(c) => {
            let mut acc = sticky;
            for m in &c.members {
                acc = walk_top_stmt(m, acc, map);
            }
            acc
        }
        A::StmtKind::Function(f) => walk_function(f, sticky, map),
        A::StmtKind::Interface(_) => sticky,
        _ => walk_stmt(s, sticky, map),
    }
}

/// Walk one function: returns the accumulated flag (its own verdict,
/// also recorded in `map`); the caller decides whether the result
/// becomes the running sticky (top-level functions) or is dropped
/// (nested functions never leak into their enclosing body).
fn walk_function(f: &A::FunctionDef, sticky_in: bool, map: &mut StickyMap) -> bool {
    let mut acc = sticky_in;
    for p in &f.sig.params {
        if let Some(d) = &p.default {
            acc = walk_expr(d, acc, map);
        }
    }
    if let Some(body) = &f.body {
        for s in body {
            acc = walk_stmt(s, acc, map);
        }
    }
    map.insert(sticky_key(f), acc);
    acc
}

fn walk_bindings(bindings: &[A::VarBinding], mut acc: bool, map: &mut StickyMap) -> bool {
    for b in bindings {
        if let Some(e) = &b.init {
            acc = walk_expr(e, acc, map);
        }
    }
    acc
}

#[allow(
    clippy::too_many_lines,
    reason = "statement walker mirrors the AST container shapes in source order"
)]
fn walk_stmt(s: &A::Stmt, mut acc: bool, map: &mut StickyMap) -> bool {
    match &s.kind {
        A::StmtKind::Function(f) => {
            let _ = walk_function(f, acc, map);
        }
        A::StmtKind::Class(c) => {
            for m in &c.members {
                acc = walk_top_stmt(m, acc, map);
            }
        }
        A::StmtKind::Block(ss) => {
            for x in ss {
                acc = walk_stmt(x, acc, map);
            }
        }
        A::StmtKind::Var(v) => {
            acc = walk_bindings(&v.bindings, acc, map);
        }
        A::StmtKind::Expr(e)
        | A::StmtKind::Throw(e)
        | A::StmtKind::DefaultXmlNamespace(e)
        | A::StmtKind::Return { expr: Some(e), .. } => {
            acc = walk_expr(e, acc, map);
        }
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            acc = walk_expr(cond, acc, map);
            acc = walk_stmt(then_branch, acc, map);
            if let Some(e) = else_branch {
                acc = walk_stmt(e, acc, map);
            }
        }
        A::StmtKind::While { cond, body } => {
            acc = walk_expr(cond, acc, map);
            acc = walk_stmt(body, acc, map);
        }
        A::StmtKind::DoWhile { body, cond } => {
            acc = walk_stmt(body, acc, map);
            acc = walk_expr(cond, acc, map);
        }
        A::StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(v)) => acc = walk_bindings(&v.bindings, acc, map),
                Some(A::ForInit::Expr(e)) => acc = walk_expr(e, acc, map),
                None => {}
            }
            if let Some(c) = cond {
                acc = walk_expr(c, acc, map);
            }
            if let Some(st) = step {
                acc = walk_expr(st, acc, map);
            }
            acc = walk_stmt(body, acc, map);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                A::ForInBinding::Var(v) => acc = walk_bindings(&v.bindings, acc, map),
                A::ForInBinding::Expr(e) => acc = walk_expr(e, acc, map),
            }
            acc = walk_expr(target, acc, map);
            acc = walk_stmt(body, acc, map);
        }
        A::StmtKind::Switch { scrutinee, cases } => {
            acc = walk_expr(scrutinee, acc, map);
            for c in cases {
                if let Some(v) = &c.value {
                    acc = walk_expr(v, acc, map);
                }
                for x in &c.body {
                    acc = walk_stmt(x, acc, map);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            acc = walk_stmt(body, acc, map);
            for c in catches {
                acc = walk_stmt(&c.body, acc, map);
            }
            if let Some(f) = finally {
                acc = walk_stmt(f, acc, map);
            }
        }
        A::StmtKind::Labeled { body, .. } => {
            acc = walk_stmt(body, acc, map);
        }
        A::StmtKind::With { target, body } => {
            acc = walk_expr(target, acc, map);
            acc = walk_stmt(body, acc, map);
        }
        A::StmtKind::SuperCall { args, .. } => {
            for a in args {
                acc = walk_expr(a, acc, map);
            }
        }
        _ => {}
    }
    acc
}

fn walk_expr(e: &A::Expr, mut acc: bool, map: &mut StickyMap) -> bool {
    match &e.kind {
        A::ExprKind::Ident(name) => {
            if name == "arguments" {
                acc = true;
            }
            acc
        }
        A::ExprKind::Function(f) => {
            let _ = walk_function(f, acc, map);
            acc
        }
        A::ExprKind::Array(items)
        | A::ExprKind::Paren(items)
        | A::ExprKind::Vector { items, .. } => {
            for x in items {
                acc = walk_expr(x, acc, map);
            }
            acc
        }
        A::ExprKind::Object(fields) => {
            for (_, v) in fields {
                acc = walk_expr(v, acc, map);
            }
            acc
        }
        A::ExprKind::Member { base, selector } => {
            acc = walk_expr(base, acc, map);
            walk_selector(&selector.kind, acc, map)
        }
        A::ExprKind::Qualified(q) => {
            if q.name.as_deref() == Some("arguments") {
                acc = true;
            }
            if let Some(x) = &q.qualifier {
                acc = walk_expr(x, acc, map);
            }
            if let Some(k) = &q.computed {
                acc = walk_expr(k, acc, map);
            }
            acc
        }
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            acc = walk_expr(callee, acc, map);
            for a in args {
                acc = walk_expr(a, acc, map);
            }
            acc
        }
        A::ExprKind::Assign { target, value, .. } => {
            acc = walk_expr(target, acc, map);
            walk_expr(value, acc, map)
        }
        A::ExprKind::Binary { left, right, .. } => {
            acc = walk_expr(left, acc, map);
            walk_expr(right, acc, map)
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand) => walk_expr(operand, acc, map),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            acc = walk_expr(cond, acc, map);
            acc = walk_expr(then_branch, acc, map);
            walk_expr(else_branch, acc, map)
        }
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => walk_expr(value, acc, map),
        A::ExprKind::Box(x) | A::ExprKind::ToObject(x) | A::ExprKind::Coerce { expr: x, .. } => {
            walk_expr(x, acc, map)
        }
        A::ExprKind::Xml { parts, .. } => {
            for p in parts {
                if let A::XmlPart::Expr(x) = p {
                    acc = walk_expr(x, acc, map);
                }
            }
            acc
        }
        _ => acc,
    }
}

fn walk_selector(sel: &A::SelectorKind, mut acc: bool, map: &mut StickyMap) -> bool {
    match sel {
        A::SelectorKind::Name(name) => {
            if name == "arguments" {
                acc = true;
            }
        }
        A::SelectorKind::Computed(e) => {
            acc = walk_expr(e, acc, map);
        }
        A::SelectorKind::Qualified(q) => {
            if q.name.as_deref() == Some("arguments") {
                acc = true;
            }
            if let Some(x) = &q.qualifier {
                acc = walk_expr(x, acc, map);
            }
            if let Some(k) = &q.computed {
                acc = walk_expr(k, acc, map);
            }
        }
        A::SelectorKind::Descendants(inner) => {
            acc = walk_selector(inner, acc, map);
        }
        A::SelectorKind::Filter(es) => {
            // Predicates run as their own frame in the reference
            // (the `[[CheckFilterOperand]]` closure): register any
            // nested functions with the entry accumulation, but do
            // not let predicate identifiers flag the enclosing body
            // (mirrors the depth rule in `scan_body_flags`).
            for e in es {
                let _ = walk_expr(e, acc, map);
            }
        }
        A::SelectorKind::ApplyType(_) => {}
    }
    acc
}
