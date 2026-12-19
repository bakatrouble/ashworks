//! Filter-touch entry defaults: vars referenced by a filter inside
//! a var initializer (see `filter_default_names`).

use asc_parser::ast as A;
use std::collections::HashSet;

/// Declared vars a filter inside a var initializer touches: every
/// declared identifier referenced in that initializer (filter base
/// and predicate names), plus the initialized variable itself only
/// when the predicate references a declared local or the binding sits
/// in a nested block (probe-verified: a top-level filter result with
/// a constant predicate gets no entry default). Statement-position
/// filters pull in nothing here (see `flip_default_names`).
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive expression walk mirroring the reference AST"
)]
pub(in super::super) fn filter_default_names(
    body: &[A::Stmt],
    declared: &HashSet<String>,
) -> HashSet<String> {
    fn contains_filter(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                matches!(selector.kind, A::SelectorKind::Filter(_))
                    || contains_filter(base)
                    || selector_has_filter(&selector.kind)
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                items.iter().any(contains_filter)
            }
            A::ExprKind::Object(fields) => fields.iter().any(|(_, v)| contains_filter(v)),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                contains_filter(callee) || args.iter().any(contains_filter)
            }
            A::ExprKind::Assign { target, value, .. } => {
                contains_filter(target) || contains_filter(value)
            }
            A::ExprKind::Binary { left, right, .. } => {
                contains_filter(left) || contains_filter(right)
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => contains_filter(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                contains_filter(cond)
                    || contains_filter(then_branch)
                    || contains_filter(else_branch)
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => contains_filter(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => contains_filter(x),
            A::ExprKind::Xml { parts, .. } => parts
                .iter()
                .any(|p| matches!(p, A::XmlPart::Expr(x) if contains_filter(x))),
            _ => false,
        }
    }
    fn selector_has_filter(k: &A::SelectorKind) -> bool {
        match k {
            A::SelectorKind::Filter(_) => true,
            A::SelectorKind::Descendants(inner) => selector_has_filter(inner),
            A::SelectorKind::Computed(e) => contains_filter(e),
            _ => false,
        }
    }
    /// All declared identifiers referenced in `e` (nested function
    /// bodies excluded): filter bases, predicate names and results.
    fn collect_idents(e: &A::Expr, out: &mut HashSet<String>, declared: &HashSet<String>) {
        match &e.kind {
            A::ExprKind::Ident(n) => {
                if declared.contains(n) {
                    out.insert(n.clone());
                }
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    collect_idents(x, out, declared);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    collect_idents(v, out, declared);
                }
            }
            A::ExprKind::Member { base, selector } => {
                collect_idents(base, out, declared);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => collect_idents(x, out, declared),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            collect_idents(x, out, declared);
                        }
                    }
                    A::SelectorKind::Descendants(inner) => {
                        if let A::SelectorKind::Filter(es) = &**inner {
                            for x in es {
                                collect_idents(x, out, declared);
                            }
                        }
                    }
                    _ => {}
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                collect_idents(callee, out, declared);
                for a in args {
                    collect_idents(a, out, declared);
                }
            }
            A::ExprKind::Binary { left, right, .. } => {
                collect_idents(left, out, declared);
                collect_idents(right, out, declared);
            }
            A::ExprKind::Unary { operand, .. } => collect_idents(operand, out, declared),
            _ => {}
        }
    }
    /// Whether any filter predicate in `e` references a declared
    /// local (the shape that defaults the filter's result variable).
    fn predicate_refs_declared(e: &A::Expr, declared: &HashSet<String>) -> bool {
        fn in_filter_preds(k: &A::SelectorKind, declared: &HashSet<String>) -> bool {
            match k {
                A::SelectorKind::Filter(es) => {
                    let mut found = HashSet::new();
                    for x in es {
                        collect_idents(x, &mut found, declared);
                    }
                    !found.is_empty()
                }
                A::SelectorKind::Descendants(inner) => in_filter_preds(inner, declared),
                _ => false,
            }
        }
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                in_filter_preds(&selector.kind, declared) || predicate_refs_declared(base, declared)
            }
            A::ExprKind::Array(items)
            | A::ExprKind::Paren(items)
            | A::ExprKind::Vector { items, .. } => {
                items.iter().any(|x| predicate_refs_declared(x, declared))
            }
            A::ExprKind::Object(fields) => fields
                .iter()
                .any(|(_, v)| predicate_refs_declared(v, declared)),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                predicate_refs_declared(callee, declared)
                    || args.iter().any(|x| predicate_refs_declared(x, declared))
            }
            A::ExprKind::Assign { target, value, .. } => {
                predicate_refs_declared(target, declared)
                    || predicate_refs_declared(value, declared)
            }
            A::ExprKind::Binary { left, right, .. } => {
                predicate_refs_declared(left, declared) || predicate_refs_declared(right, declared)
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => predicate_refs_declared(operand, declared),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                predicate_refs_declared(cond, declared)
                    || predicate_refs_declared(then_branch, declared)
                    || predicate_refs_declared(else_branch, declared)
            }
            A::ExprKind::As { value, .. } | A::ExprKind::InstanceOf { value, .. } => {
                predicate_refs_declared(value, declared)
            }
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => predicate_refs_declared(x, declared),
            A::ExprKind::Xml { parts, .. } => parts
                .iter()
                .any(|p| matches!(p, A::XmlPart::Expr(x) if predicate_refs_declared(x, declared))),
            _ => false,
        }
    }
    /// Whether the statement is an empty (nested) block — the shape
    /// that does not count as catch work for activation (mirrors the
    /// emitter's try-activation trigger).
    fn stmt_is_empty(s: &A::Stmt) -> bool {
        match &s.kind {
            A::StmtKind::Block(ss) => ss.iter().all(stmt_is_empty),
            _ => false,
        }
    }
    fn expr_has_function(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Function(_) => true,
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                items.iter().any(expr_has_function)
            }
            A::ExprKind::Object(fields) => fields.iter().any(|(_, v)| expr_has_function(v)),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                expr_has_function(callee) || args.iter().any(expr_has_function)
            }
            A::ExprKind::Binary { left, right, .. } => {
                expr_has_function(left) || expr_has_function(right)
            }
            A::ExprKind::Unary { operand, .. } => expr_has_function(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                expr_has_function(cond)
                    || expr_has_function(then_branch)
                    || expr_has_function(else_branch)
            }
            A::ExprKind::Member { base, selector } => {
                expr_has_function(base)
                    || match &selector.kind {
                        A::SelectorKind::Computed(x) => expr_has_function(x),
                        A::SelectorKind::Filter(es) => es.iter().any(expr_has_function),
                        _ => false,
                    }
            }
            _ => false,
        }
    }
    fn walk(
        stmts: &[A::Stmt],
        out: &mut HashSet<String>,
        declared: &HashSet<String>,
        depth: usize,
        activated: &mut bool,
    ) {
        for s in stmts {
            match &s.kind {
                // Only filters inside var initializers pull in defaults
                // (verified: statement-position filters do not).
                A::StmtKind::Var(v) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            if contains_filter(e) {
                                // The result var defaults when no
                                // activator preceded this initializer.
                                if declared.contains(&b.name)
                                    && (depth >= 1
                                        || !*activated
                                        || predicate_refs_declared(e, declared))
                                {
                                    out.insert(b.name.clone());
                                }
                                collect_idents(e, out, declared);
                            }
                            if contains_filter(e) || expr_has_function(e) {
                                *activated = true;
                            }
                        }
                    }
                }
                A::StmtKind::Block(ss) => walk(ss, out, declared, depth + 1, activated),
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    walk(
                        std::slice::from_ref(then_branch),
                        out,
                        declared,
                        depth + 1,
                        activated,
                    );
                    if let Some(e) = else_branch {
                        walk(std::slice::from_ref(e), out, declared, depth + 1, activated);
                    }
                }
                A::StmtKind::For { body, .. } | A::StmtKind::While { body, .. } => {
                    walk(
                        std::slice::from_ref(body),
                        out,
                        declared,
                        depth + 1,
                        activated,
                    );
                }
                A::StmtKind::Try {
                    catches, finally, ..
                } if finally.is_some() || catches.iter().any(|c| !stmt_is_empty(&c.body)) => {
                    *activated = true;
                }
                A::StmtKind::With { .. } | A::StmtKind::Function(_) => {
                    *activated = true;
                }
                A::StmtKind::Expr(e) if contains_filter(e) || expr_has_function(e) => {
                    *activated = true;
                }
                _ => {}
            }
        }
    }
    let mut out = HashSet::new();
    let mut activated = false;
    walk(body, &mut out, declared, 0, &mut activated);
    out
}
