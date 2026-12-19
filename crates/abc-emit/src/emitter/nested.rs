//! Directly-nested function collection (declarations and expressions).

use asc_parser::ast as A;

/// Directly-nested functions of a body (declarations and expressions),
/// in source order. Every expression position is walked: the reference
/// builds nested methods before the enclosing body, so their indices and
/// pool entries precede it.
/// Directly-nested functions of a body, tagged with their origin:
/// `true` for function expressions, `false` for declarations. The third
/// element is the definition-site scope surplus: one per enclosing
/// `with` body or `catch` handler within the current function — the
/// reference scope chain carries a `WithBuilder`/`CatchBuilder` scope
/// there (`FlowAnalyzer` snapshots the chain for hoisted functions),
/// so a nested function's `init_scope` counts them.
pub(super) fn collect_nested_tagged(stmts: &[A::Stmt]) -> Vec<(A::FunctionDef, bool, u32)> {
    let mut out = Vec::new();
    for s in stmts {
        collect_stmt(s, &mut out, 0, 0);
    }
    out
}

#[allow(
    clippy::too_many_lines,
    reason = "exhaustive single-function walk keeps nested-function order obvious; arms are independent"
)]
#[allow(
    clippy::cognitive_complexity,
    reason = "one match arm per statement/expression shape mirroring the reference AST walk"
)]
fn collect_stmt(s: &A::Stmt, out: &mut Vec<(A::FunctionDef, bool, u32)>, depth: u32, extra: u32) {
    match &s.kind {
        A::StmtKind::Function(f) => {
            if depth == 0 {
                out.push((f.clone(), false, extra));
            }
        }
        A::StmtKind::Block(ss) => {
            for x in ss {
                collect_stmt(x, out, depth, extra);
            }
        }
        A::StmtKind::Expr(e)
        | A::StmtKind::Return { expr: Some(e), .. }
        | A::StmtKind::Throw(e)
        | A::StmtKind::DefaultXmlNamespace(e)
        | A::StmtKind::NamespaceDef { value: Some(e), .. } => {
            collect_expr(e, out, extra);
        }
        A::StmtKind::Var(v) => {
            for b in &v.bindings {
                if let Some(e) = &b.init {
                    collect_expr(e, out, extra);
                }
            }
        }
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_expr(cond, out, extra);
            collect_stmt(then_branch, out, depth + 1, extra);
            if let Some(e) = else_branch {
                collect_stmt(e, out, depth + 1, extra);
            }
        }
        A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
            collect_expr(cond, out, extra);
            collect_stmt(body, out, depth + 1, extra);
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
                        if let Some(e) = &b.init {
                            collect_expr(e, out, extra);
                        }
                    }
                }
                Some(A::ForInit::Expr(e)) => collect_expr(e, out, extra),
                None => {}
            }
            if let Some(c) = cond {
                collect_expr(c, out, extra);
            }
            if let Some(st) = step {
                collect_expr(st, out, extra);
            }
            collect_stmt(body, out, depth + 1, extra);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            if let A::ForInBinding::Var(v) = binding {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        collect_expr(e, out, extra);
                    }
                }
            }
            collect_expr(target, out, extra);
            collect_stmt(body, out, depth + 1, extra);
        }
        A::StmtKind::Switch { scrutinee, cases } => {
            collect_expr(scrutinee, out, extra);
            for c in cases {
                if let Some(v) = &c.value {
                    collect_expr(v, out, extra);
                }
                for x in &c.body {
                    collect_stmt(x, out, depth + 1, extra);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            collect_stmt(body, out, depth + 1, extra);
            for c in catches {
                collect_stmt(&c.body, out, depth + 1, extra + 1);
            }
            if let Some(f) = finally {
                collect_stmt(f, out, depth + 1, extra);
            }
        }
        A::StmtKind::SuperCall { args, .. } => {
            for a in args {
                collect_expr(a, out, extra);
            }
        }
        A::StmtKind::With { target, body } => {
            collect_expr(target, out, extra);
            collect_stmt(body, out, depth + 1, extra + 1);
        }
        A::StmtKind::Labeled { body, .. } => collect_stmt(body, out, depth, extra),
        _ => {}
    }
}

fn collect_expr(e: &A::Expr, out: &mut Vec<(A::FunctionDef, bool, u32)>, extra: u32) {
    match &e.kind {
        A::ExprKind::Function(f) => out.push(((**f).clone(), true, extra)),
        A::ExprKind::Array(items)
        | A::ExprKind::Paren(items)
        | A::ExprKind::Vector { items, .. } => {
            for x in items {
                collect_expr(x, out, extra);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, v) in fields {
                collect_expr(v, out, extra);
            }
        }
        A::ExprKind::Member { base, selector } => {
            collect_expr(base, out, extra);
            collect_selector(selector, out, extra);
        }
        A::ExprKind::Qualified(q) => collect_qualified(q, out, extra),
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            collect_expr(callee, out, extra);
            for a in args {
                collect_expr(a, out, extra);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            collect_expr(target, out, extra);
            collect_expr(value, out, extra);
        }
        A::ExprKind::Binary { left, right, .. } => {
            collect_expr(left, out, extra);
            collect_expr(right, out, extra);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand) => collect_expr(operand, out, extra),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_expr(cond, out, extra);
            collect_expr(then_branch, out, extra);
            collect_expr(else_branch, out, extra);
        }
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => collect_expr(value, out, extra),
        A::ExprKind::Box(x) | A::ExprKind::ToObject(x) | A::ExprKind::Coerce { expr: x, .. } => {
            collect_expr(x, out, extra);
        }
        A::ExprKind::Xml { parts, .. } => {
            for p in parts {
                if let A::XmlPart::Expr(x) = p {
                    collect_expr(x, out, extra);
                }
            }
        }
        _ => {}
    }
}

fn collect_selector(sel: &A::Selector, out: &mut Vec<(A::FunctionDef, bool, u32)>, extra: u32) {
    match &sel.kind {
        A::SelectorKind::Computed(e) => collect_expr(e, out, extra),
        A::SelectorKind::Qualified(q) => collect_qualified(q, out, extra),
        A::SelectorKind::Descendants(inner) => collect_selector_inner(inner, out, extra),
        A::SelectorKind::Filter(es) => {
            for e in es {
                collect_expr(e, out, extra);
            }
        }
        A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
    }
}

fn collect_selector_inner(
    sel: &A::SelectorKind,
    out: &mut Vec<(A::FunctionDef, bool, u32)>,
    extra: u32,
) {
    match sel {
        A::SelectorKind::Computed(e) => collect_expr(e, out, extra),
        A::SelectorKind::Qualified(q) => collect_qualified(q, out, extra),
        A::SelectorKind::Descendants(next) => collect_selector_inner(next, out, extra),
        A::SelectorKind::Filter(es) => {
            for e in es {
                collect_expr(e, out, extra);
            }
        }
        _ => {}
    }
}

fn collect_qualified(q: &A::Qualified, out: &mut Vec<(A::FunctionDef, bool, u32)>, extra: u32) {
    if let Some(x) = &q.qualifier {
        collect_expr(x, out, extra);
    }
    if let Some(k) = &q.computed {
        collect_expr(k, out, extra);
    }
}
