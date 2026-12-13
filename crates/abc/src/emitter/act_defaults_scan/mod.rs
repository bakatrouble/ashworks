//! Entry-default name scans: `try`-touched and filter-touched vars.

use asc_frontend::ast as A;
use std::collections::HashSet;

mod use_before_decl;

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
            A::ExprKind::Assign { target, value, .. } => {
                refs_expr(target, out);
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
            match s {
                A::Stmt::Try {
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
                A::Stmt::Block(ss) => refs_stmts(ss, out, declared, collect),
                A::Stmt::Var(v) => {
                    if collect {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                refs_expr(e, out);
                            }
                        }
                    }
                }
                A::Stmt::Expr(e) | A::Stmt::Return(Some(e)) | A::Stmt::Throw(e) => {
                    if collect {
                        refs_expr(e, out);
                    }
                }
                A::Stmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    refs_stmts(std::slice::from_ref(then_branch), out, declared, collect);
                    if let Some(e) = else_branch {
                        refs_stmts(std::slice::from_ref(e), out, declared, collect);
                    }
                }
                A::Stmt::While { body, .. }
                | A::Stmt::DoWhile { body, .. }
                | A::Stmt::With { body, .. }
                | A::Stmt::Labeled { body, .. } => {
                    refs_stmts(std::slice::from_ref(body), out, declared, collect);
                }
                A::Stmt::For { body, .. } | A::Stmt::ForIn { body, .. } => {
                    if collect {
                        refs_headers(s, out, declared);
                    }
                    refs_stmts(std::slice::from_ref(body), out, declared, collect);
                }
                A::Stmt::Switch { .. } if collect => {
                    refs_headers(s, out, declared);
                }
                _ => {}
            }
        }
    }
    /// Header/case expressions of `for`/`for-in`/`switch` statements
    /// (only reached when collecting, i.e. inside a try region).
    fn refs_headers(s: &A::Stmt, out: &mut HashSet<String>, declared: &HashSet<String>) {
        match s {
            A::Stmt::For {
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
            A::Stmt::ForIn {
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
            A::Stmt::Switch { scrutinee, cases } => {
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

/// Declared vars a filter inside a var initializer touches: the
/// initialized variable and every declared identifier referenced in
/// that initializer (filter base and predicate names). Verified on
/// `x.b.(…)` fixtures; statement-position filters pull in nothing.
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive expression walk mirroring the reference AST"
)]
pub(super) fn filter_default_names(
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
    fn walk(stmts: &[A::Stmt], out: &mut HashSet<String>, declared: &HashSet<String>) {
        for s in stmts {
            match s {
                // Only filters inside var initializers pull in defaults
                // (verified: statement-position filters do not).
                A::Stmt::Var(v) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init
                            && contains_filter(e)
                        {
                            if declared.contains(&b.name) {
                                out.insert(b.name.clone());
                            }
                            collect_idents(e, out, declared);
                        }
                    }
                }
                A::Stmt::Block(ss) => walk(ss, out, declared),
                A::Stmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    walk(std::slice::from_ref(then_branch), out, declared);
                    if let Some(e) = else_branch {
                        walk(std::slice::from_ref(e), out, declared);
                    }
                }
                A::Stmt::For { body, .. } | A::Stmt::While { body, .. } => {
                    walk(std::slice::from_ref(body), out, declared);
                }
                _ => {}
            }
        }
    }
    let mut out = HashSet::new();
    walk(body, &mut out, declared);
    out
}
