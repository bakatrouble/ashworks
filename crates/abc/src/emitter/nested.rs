//! Directly-nested function collection (declarations and expressions).

use asc_frontend::ast as A;

/// Directly-nested functions of a body (declarations and expressions),
/// in source order. Every expression position is walked: the reference
/// builds nested methods before the enclosing body, so their indices and
/// pool entries precede it.
/// Directly-nested functions of a body, tagged with their origin:
/// `true` for function expressions, `false` for declarations.
pub(super) fn collect_nested_tagged(stmts: &[A::Stmt]) -> Vec<(A::FunctionDef, bool)> {
    let mut out = Vec::new();
    for s in stmts {
        collect_stmt(s, &mut out, 0);
    }
    out
}

#[allow(
    clippy::cognitive_complexity,
    reason = "one match arm per statement/expression shape mirroring the reference AST walk"
)]
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive single-function walk keeps nested-function order obvious; arms are independent"
)]
fn collect_stmt(s: &A::Stmt, out: &mut Vec<(A::FunctionDef, bool)>, depth: u32) {
    match s {
        A::Stmt::Function(f) => {
            if depth == 0 {
                out.push((f.clone(), false));
            }
        }
        A::Stmt::Block(ss) => {
            for x in ss {
                collect_stmt(x, out, depth);
            }
        }
        A::Stmt::Expr(e)
        | A::Stmt::Return { expr: Some(e), .. }
        | A::Stmt::Throw(e)
        | A::Stmt::DefaultXmlNamespace(e)
        | A::Stmt::NamespaceDef { value: Some(e), .. } => {
            collect_expr(e, out);
        }
        A::Stmt::Var(v) => {
            for b in &v.bindings {
                if let Some(e) = &b.init {
                    collect_expr(e, out);
                }
            }
        }
        A::Stmt::If {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_expr(cond, out);
            collect_stmt(then_branch, out, depth + 1);
            if let Some(e) = else_branch {
                collect_stmt(e, out, depth + 1);
            }
        }
        A::Stmt::While { cond, body } | A::Stmt::DoWhile { body, cond } => {
            collect_expr(cond, out);
            collect_stmt(body, out, depth + 1);
        }
        A::Stmt::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(v)) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            collect_expr(e, out);
                        }
                    }
                }
                Some(A::ForInit::Expr(e)) => collect_expr(e, out),
                None => {}
            }
            if let Some(c) = cond {
                collect_expr(c, out);
            }
            if let Some(st) = step {
                collect_expr(st, out);
            }
            collect_stmt(body, out, depth + 1);
        }
        A::Stmt::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            if let A::ForInBinding::Var(v) = binding {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        collect_expr(e, out);
                    }
                }
            }
            collect_expr(target, out);
            collect_stmt(body, out, depth + 1);
        }
        A::Stmt::Switch { scrutinee, cases } => {
            collect_expr(scrutinee, out);
            for c in cases {
                if let Some(v) = &c.value {
                    collect_expr(v, out);
                }
                for x in &c.body {
                    collect_stmt(x, out, depth + 1);
                }
            }
        }
        A::Stmt::Try {
            body,
            catches,
            finally,
        } => {
            collect_stmt(body, out, depth + 1);
            for c in catches {
                collect_stmt(&c.body, out, depth + 1);
            }
            if let Some(f) = finally {
                collect_stmt(f, out, depth + 1);
            }
        }
        A::Stmt::SuperCall { args, .. } => {
            for a in args {
                collect_expr(a, out);
            }
        }
        A::Stmt::With { target, body } => {
            collect_expr(target, out);
            collect_stmt(body, out, depth + 1);
        }
        A::Stmt::Labeled { body, .. } => collect_stmt(body, out, depth),
        _ => {}
    }
}

fn collect_expr(e: &A::Expr, out: &mut Vec<(A::FunctionDef, bool)>) {
    match &e.kind {
        A::ExprKind::Function(f) => out.push(((**f).clone(), true)),
        A::ExprKind::Array(items)
        | A::ExprKind::Paren(items)
        | A::ExprKind::Vector { items, .. } => {
            for x in items {
                collect_expr(x, out);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, v) in fields {
                collect_expr(v, out);
            }
        }
        A::ExprKind::Member { base, selector } => {
            collect_expr(base, out);
            collect_selector(selector, out);
        }
        A::ExprKind::Qualified(q) => collect_qualified(q, out),
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            collect_expr(callee, out);
            for a in args {
                collect_expr(a, out);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            collect_expr(target, out);
            collect_expr(value, out);
        }
        A::ExprKind::Binary { left, right, .. } => {
            collect_expr(left, out);
            collect_expr(right, out);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand) => collect_expr(operand, out),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_expr(cond, out);
            collect_expr(then_branch, out);
            collect_expr(else_branch, out);
        }
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => collect_expr(value, out),
        A::ExprKind::Box(x) | A::ExprKind::ToObject(x) | A::ExprKind::Coerce { expr: x, .. } => {
            collect_expr(x, out);
        }
        A::ExprKind::Xml { parts, .. } => {
            for p in parts {
                if let A::XmlPart::Expr(x) = p {
                    collect_expr(x, out);
                }
            }
        }
        _ => {}
    }
}

fn collect_selector(sel: &A::Selector, out: &mut Vec<(A::FunctionDef, bool)>) {
    match &sel.kind {
        A::SelectorKind::Computed(e) => collect_expr(e, out),
        A::SelectorKind::Qualified(q) => collect_qualified(q, out),
        A::SelectorKind::Descendants(inner) => collect_selector_inner(inner, out),
        A::SelectorKind::Filter(es) => {
            for e in es {
                collect_expr(e, out);
            }
        }
        A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
    }
}

fn collect_selector_inner(sel: &A::SelectorKind, out: &mut Vec<(A::FunctionDef, bool)>) {
    match sel {
        A::SelectorKind::Computed(e) => collect_expr(e, out),
        A::SelectorKind::Qualified(q) => collect_qualified(q, out),
        A::SelectorKind::Descendants(next) => collect_selector_inner(next, out),
        A::SelectorKind::Filter(es) => {
            for e in es {
                collect_expr(e, out);
            }
        }
        _ => {}
    }
}

fn collect_qualified(q: &A::Qualified, out: &mut Vec<(A::FunctionDef, bool)>) {
    if let Some(x) = &q.qualifier {
        collect_expr(x, out);
    }
    if let Some(k) = &q.computed {
        collect_expr(k, out);
    }
}
