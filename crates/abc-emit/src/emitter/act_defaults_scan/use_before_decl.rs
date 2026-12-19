//! Source-order use-before-declaration scan (see `mod` docs).

use asc_parser::ast as A;
use std::collections::HashSet;

/// Declared vars loaded before their declaration point in textual
/// execution order (nested function bodies excluded): the reference
/// flags those slots `needsInit` (`usedBeforeInitialized`).
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::match_same_arms,
    reason = "exhaustive source-order walk mirroring the reference AST traversal"
)]
pub(in super::super) fn use_before_decl_names(
    body: &[A::Stmt],
    declared: &HashSet<String>,
    params: &[A::Param],
) -> HashSet<String> {
    fn walk_expr(
        e: &A::Expr,
        declared: &HashSet<String>,
        init: &HashSet<String>,
        out: &mut HashSet<String>,
    ) {
        match &e.kind {
            A::ExprKind::Ident(n) => {
                if declared.contains(n) && !init.contains(n) {
                    out.insert(n.clone());
                }
            }
            A::ExprKind::Function(_) => {}
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    walk_expr(x, declared, init, out);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    walk_expr(v, declared, init, out);
                }
            }
            A::ExprKind::Member { base, selector } => {
                walk_expr(base, declared, init, out);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => walk_expr(x, declared, init, out),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            walk_expr(x, declared, init, out);
                        }
                    }
                    A::SelectorKind::Descendants(inner) => {
                        if let A::SelectorKind::Name(_) = &**inner {}
                        // recurse into computed qualified
                    }
                    A::SelectorKind::Qualified(q) => {
                        if let Some(x) = &q.qualifier {
                            walk_expr(x, declared, init, out);
                        }
                        if let Some(x) = &q.computed {
                            walk_expr(x, declared, init, out);
                        }
                    }
                    _ => {}
                }
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    walk_expr(x, declared, init, out);
                }
                if let Some(x) = &q.computed {
                    walk_expr(x, declared, init, out);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                walk_expr(callee, declared, init, out);
                for a in args {
                    walk_expr(a, declared, init, out);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                walk_expr(target, declared, init, out);
                walk_expr(value, declared, init, out);
            }
            A::ExprKind::Binary { left, right, .. } => {
                walk_expr(left, declared, init, out);
                walk_expr(right, declared, init, out);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => walk_expr(operand, declared, init, out),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                walk_expr(cond, declared, init, out);
                walk_expr(then_branch, declared, init, out);
                walk_expr(else_branch, declared, init, out);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => walk_expr(value, declared, init, out),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => walk_expr(x, declared, init, out),
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        walk_expr(x, declared, init, out);
                    }
                }
            }
            A::ExprKind::Vector { items, .. } => {
                for x in items {
                    walk_expr(x, declared, init, out);
                }
            }
            _ => {}
        }
    }
    fn stmt_span(s: &A::Stmt) -> usize {
        match &s.kind {
            A::StmtKind::Var(v) => v.span.offset,
            A::StmtKind::Function(f) => f.span.offset,
            A::StmtKind::Expr(e) => e.span.offset,
            A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => e.span.offset,
            A::StmtKind::If { cond, .. } => cond.span.offset,
            A::StmtKind::While { cond, .. } => cond.span.offset,
            A::StmtKind::DoWhile { cond, .. } => cond.span.offset,
            A::StmtKind::For {
                cond, step, init, ..
            } => {
                if let Some(A::ForInit::Var(v)) = init {
                    v.span.offset
                } else if let Some(A::ForInit::Expr(e)) = init {
                    e.span.offset
                } else if let Some(c) = cond {
                    c.span.offset
                } else if let Some(st) = step {
                    st.span.offset
                } else {
                    usize::MAX
                }
            }
            A::StmtKind::ForIn { target, .. } => target.span.offset,
            A::StmtKind::Switch { scrutinee, .. } => scrutinee.span.offset,
            A::StmtKind::Try { .. } | A::StmtKind::Labeled { .. } => usize::MAX,
            A::StmtKind::With { target, .. } => target.span.offset,
            A::StmtKind::SuperCall { args, .. } => {
                args.first().map_or(usize::MAX, |e| e.span.offset)
            }
            A::StmtKind::NamespaceDef { span, .. }
            | A::StmtKind::Break { span, .. }
            | A::StmtKind::Continue { span, .. }
            | A::StmtKind::UseNamespace { span, .. } => span.offset,
            _ => usize::MAX,
        }
    }
    fn walk_stmts(
        /*dbg*/
        stmts: &[A::Stmt],
        declared: &HashSet<String>,
        init: &mut HashSet<String>,
        out: &mut HashSet<String>,
    ) {
        let mut order: Vec<usize> = (0..stmts.len()).collect();
        order.sort_by_key(|&i| (stmt_span(&stmts[i]), i));
        for i in order {
            walk_stmt(&stmts[i], declared, init, out);
        }
    }
    fn walk_stmt(
        s: &A::Stmt,
        declared: &HashSet<String>,
        init: &mut HashSet<String>,
        out: &mut HashSet<String>,
    ) {
        match &s.kind {
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        walk_expr(e, declared, init, out);
                    }
                    init.insert(b.name.clone());
                }
            }
            A::StmtKind::Function(f) => {
                if let Some(n) = &f.name {
                    init.insert(n.clone());
                }
            }
            A::StmtKind::Block(ss) => walk_stmts(ss, declared, init, out),
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                walk_expr(cond, declared, init, out);
                walk_stmt(then_branch, declared, init, out);
                if let Some(e) = else_branch {
                    walk_stmt(e, declared, init, out);
                }
            }
            A::StmtKind::While { cond, body } => {
                walk_expr(cond, declared, init, out);
                walk_stmt(body, declared, init, out);
            }
            A::StmtKind::DoWhile { body, cond } => {
                walk_stmt(body, declared, init, out);
                walk_expr(cond, declared, init, out);
            }
            A::StmtKind::For {
                init: for_init,
                cond,
                step,
                body,
            } => {
                match for_init {
                    Some(A::ForInit::Var(v)) => {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                walk_expr(e, declared, init, out);
                            }
                            init.insert(b.name.clone());
                        }
                    }
                    Some(A::ForInit::Expr(e)) => walk_expr(e, declared, init, out),
                    None => {}
                }
                if let Some(c) = cond {
                    walk_expr(c, declared, init, out);
                }
                walk_stmt(body, declared, init, out);
                if let Some(st) = step {
                    walk_expr(st, declared, init, out);
                }
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                walk_expr(target, declared, init, out);
                if let A::ForInBinding::Var(v) = binding {
                    for b in &v.bindings {
                        init.insert(b.name.clone());
                    }
                }
                walk_stmt(body, declared, init, out);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                walk_expr(scrutinee, declared, init, out);
                for c in cases {
                    if let Some(v) = &c.value {
                        walk_expr(v, declared, init, out);
                    }
                    walk_stmts(&c.body, declared, init, out);
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                walk_stmt(body, declared, init, out);
                for c in catches {
                    walk_stmt(&c.body, declared, init, out);
                }
                if let Some(f) = finally {
                    walk_stmt(f, declared, init, out);
                }
            }
            A::StmtKind::With { target, body } => {
                walk_expr(target, declared, init, out);
                walk_stmt(body, declared, init, out);
            }
            A::StmtKind::Labeled { body, .. } => walk_stmt(body, declared, init, out),
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => walk_expr(e, declared, init, out),
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    walk_expr(a, declared, init, out);
                }
            }
            _ => {}
        }
    }
    let mut init: HashSet<String> = params.iter().map(|p| p.name.clone()).collect();
    let mut out = HashSet::new();
    walk_stmts(body, declared, &mut init, &mut out);
    out
}
