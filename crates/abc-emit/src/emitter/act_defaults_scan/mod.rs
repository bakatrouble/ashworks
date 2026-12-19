//! Entry-default name scans: `try`-touched and filter-touched vars.

use asc_parser::ast as A;
use std::collections::HashSet;

mod filter;
mod flip_filter;
mod use_before_decl;

pub(super) use filter::filter_default_names;
pub(super) use flip_filter::flip_default_names;
pub(super) use use_before_decl::use_before_decl_names;

/// Declared vars referenced inside any `try`/`catch`/`finally` of this
/// function (nested function bodies excluded).
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive statement walk mirroring the reference AST"
)]
pub(super) fn try_default_names(body: &[A::Stmt], declared: &HashSet<String>) -> HashSet<String> {
    fn refs_expr(e: &A::Expr, out: &mut HashSet<String>) {
        match &e.kind {
            A::ExprKind::Ident(n) => {
                out.insert(n.clone());
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                for x in items {
                    refs_expr(x, out);
                }
            }
            A::ExprKind::Member { base, selector } => {
                refs_expr(base, out);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => refs_expr(x, out),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            refs_expr(x, out);
                        }
                    }
                    _ => {}
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                refs_expr(callee, out);
                for a in args {
                    refs_expr(a, out);
                }
            }
            A::ExprKind::Assign { op, target, value } => {
                // A plain `=` to a bare identifier is a write, not a
                // read: the reference does not default a var only
                // written inside `try` (probe-verified). Compound
                // ops and member/computed targets still read.
                if *op != A::AssignOp::Eq || !matches!(target.kind, A::ExprKind::Ident(_)) {
                    refs_expr(target, out);
                }
                refs_expr(value, out);
            }
            A::ExprKind::Binary { left, right, .. } => {
                refs_expr(left, out);
                refs_expr(right, out);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => refs_expr(operand, out),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                refs_expr(cond, out);
                refs_expr(then_branch, out);
                refs_expr(else_branch, out);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => refs_expr(value, out),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => refs_expr(x, out),
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        refs_expr(x, out);
                    }
                }
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    refs_expr(x, out);
                }
                if let Some(k) = &q.computed {
                    refs_expr(k, out);
                }
            }
            _ => {}
        }
    }
    fn refs_stmts(
        stmts: &[A::Stmt],
        out: &mut HashSet<String>,
        declared: &HashSet<String>,
        collect: bool,
    ) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    let mut found = HashSet::new();
                    refs_stmts(std::slice::from_ref(body), &mut found, declared, true);
                    for c in catches {
                        refs_stmts(std::slice::from_ref(&c.body), &mut found, declared, true);
                    }
                    if let Some(f) = finally {
                        refs_stmts(std::slice::from_ref(f), &mut found, declared, true);
                    }
                    out.extend(found.into_iter().filter(|n| declared.contains(n)));
                }
                A::StmtKind::Block(ss) => refs_stmts(ss, out, declared, collect),
                A::StmtKind::Var(v) => {
                    if collect {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                refs_expr(e, out);
                            }
                        }
                    }
                }
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e) => {
                    if collect {
                        refs_expr(e, out);
                    }
                }
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    refs_stmts(std::slice::from_ref(then_branch), out, declared, collect);
                    if let Some(e) = else_branch {
                        refs_stmts(std::slice::from_ref(e), out, declared, collect);
                    }
                }
                A::StmtKind::While { body, .. }
                | A::StmtKind::DoWhile { body, .. }
                | A::StmtKind::With { body, .. }
                | A::StmtKind::Labeled { body, .. } => {
                    refs_stmts(std::slice::from_ref(body), out, declared, collect);
                }
                A::StmtKind::For { body, .. } | A::StmtKind::ForIn { body, .. } => {
                    if collect {
                        refs_headers(s, out, declared);
                    }
                    refs_stmts(std::slice::from_ref(body), out, declared, collect);
                }
                A::StmtKind::Switch { .. } if collect => {
                    refs_headers(s, out, declared);
                }
                _ => {}
            }
        }
    }
    /// Header/case expressions of `for`/`for-in`/`switch` statements
    /// (only reached when collecting, i.e. inside a try region).
    fn refs_headers(s: &A::Stmt, out: &mut HashSet<String>, declared: &HashSet<String>) {
        match &s.kind {
            A::StmtKind::For {
                init, cond, step, ..
            } => {
                if let Some(A::ForInit::Var(v)) = init {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            refs_expr(e, out);
                        }
                    }
                }
                if let Some(A::ForInit::Expr(e)) = init {
                    refs_expr(e, out);
                }
                if let Some(c) = cond {
                    refs_expr(c, out);
                }
                if let Some(s) = step {
                    refs_expr(s, out);
                }
            }
            A::StmtKind::ForIn {
                binding, target, ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                refs_expr(e, out);
                            }
                        }
                    }
                    A::ForInBinding::Expr(e) => refs_expr(e, out),
                }
                refs_expr(target, out);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                refs_expr(scrutinee, out);
                for c in cases {
                    if let Some(v) = &c.value {
                        refs_expr(v, out);
                    }
                    refs_stmts(&c.body, out, declared, true);
                }
            }
            _ => {}
        }
    }
    let mut out = HashSet::new();
    refs_stmts(body, &mut out, declared, false);
    out
}
