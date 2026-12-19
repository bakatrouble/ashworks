//! Captured-variable name analysis for nested closures.

use asc_parser::ast as A;
use std::collections::HashSet;

/// Names declared in this function that a nested function references
/// (directly or through intermediate closures), unless an intermediate
/// function declares the name itself. Such slots need entry defaults.
pub(super) fn captured_var_names(body: &[A::Stmt], declared: &HashSet<String>) -> HashSet<String> {
    let mut out = HashSet::new();
    cap_stmts(body, declared, &HashSet::new(), &mut out);
    out
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "exhaustive statement walk mirroring the reference AST"
)]
fn cap_stmts(
    stmts: &[A::Stmt],
    declared: &HashSet<String>,
    shadow: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    for s in stmts {
        match &s.kind {
            A::StmtKind::Function(f) => cap_function(f, declared, shadow, out),
            A::StmtKind::Block(ss) => cap_stmts(ss, declared, shadow, out),
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(e) = &b.init {
                        cap_expr(e, declared, shadow, out);
                    }
                }
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => cap_expr(e, declared, shadow, out),
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                cap_expr(cond, declared, shadow, out);
                cap_stmts(std::slice::from_ref(then_branch), declared, shadow, out);
                if let Some(e) = else_branch {
                    cap_stmts(std::slice::from_ref(e), declared, shadow, out);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
                cap_expr(cond, declared, shadow, out);
                cap_stmts(std::slice::from_ref(body), declared, shadow, out);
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
                                cap_expr(e, declared, shadow, out);
                            }
                        }
                    }
                    Some(A::ForInit::Expr(e)) => cap_expr(e, declared, shadow, out),
                    None => {}
                }
                if let Some(c) = cond {
                    cap_expr(c, declared, shadow, out);
                }
                if let Some(s) = step {
                    cap_expr(s, declared, shadow, out);
                }
                cap_stmts(std::slice::from_ref(body), declared, shadow, out);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                if let A::ForInBinding::Expr(e) = binding {
                    cap_expr(e, declared, shadow, out);
                }
                cap_expr(target, declared, shadow, out);
                cap_stmts(std::slice::from_ref(body), declared, shadow, out);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                cap_expr(scrutinee, declared, shadow, out);
                for c in cases {
                    if let Some(v) = &c.value {
                        cap_expr(v, declared, shadow, out);
                    }
                    cap_stmts(&c.body, declared, shadow, out);
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                cap_stmts(std::slice::from_ref(body), declared, shadow, out);
                for c in catches {
                    cap_stmts(std::slice::from_ref(&c.body), declared, shadow, out);
                }
                if let Some(f) = finally {
                    cap_stmts(std::slice::from_ref(f), declared, shadow, out);
                }
            }
            A::StmtKind::With { target, body } => {
                cap_expr(target, declared, shadow, out);
                cap_stmts(std::slice::from_ref(body), declared, shadow, out);
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    cap_expr(a, declared, shadow, out);
                }
            }
            _ => {}
        }
    }
}

/// Shadow-set marker: present once the walk is inside a nested
/// function (outer-body references are not captures).
const CAP_INSIDE: &str = "\0cap-inside";

fn cap_function(
    f: &A::FunctionDef,
    declared: &HashSet<String>,
    shadow: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    let mut inner: HashSet<String> = shadow.clone();
    inner.insert(CAP_INSIDE.to_string());
    if let Some(name) = &f.name {
        inner.insert(name.clone());
    }
    if let Some(body) = &f.body {
        for s in super::act_slots::collect_act_slots(&f.sig.params, body) {
            inner.insert(s.name);
        }
        cap_stmts(body, declared, &inner, out);
    }
}

fn cap_expr(
    e: &A::Expr,
    declared: &HashSet<String>,
    shadow: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    match &e.kind {
        A::ExprKind::Ident(name) => {
            if shadow.contains(CAP_INSIDE) && declared.contains(name) && !shadow.contains(name) {
                out.insert(name.clone());
            }
        }
        A::ExprKind::Function(f) => cap_function(f, declared, shadow, out),
        A::ExprKind::Array(items)
        | A::ExprKind::Paren(items)
        | A::ExprKind::Vector { items, .. } => {
            for x in items {
                cap_expr(x, declared, shadow, out);
            }
        }
        A::ExprKind::Object(fields) => {
            for (_, v) in fields {
                cap_expr(v, declared, shadow, out);
            }
        }
        A::ExprKind::Member { base, selector } => {
            cap_expr(base, declared, shadow, out);
            cap_selector(selector, declared, shadow, out);
        }
        A::ExprKind::Qualified(q) => {
            if let Some(x) = &q.qualifier {
                cap_expr(x, declared, shadow, out);
            }
            if let Some(k) = &q.computed {
                cap_expr(k, declared, shadow, out);
            }
        }
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            cap_expr(callee, declared, shadow, out);
            for a in args {
                cap_expr(a, declared, shadow, out);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            cap_expr(target, declared, shadow, out);
            cap_expr(value, declared, shadow, out);
        }
        A::ExprKind::Binary { left, right, .. } => {
            cap_expr(left, declared, shadow, out);
            cap_expr(right, declared, shadow, out);
        }
        A::ExprKind::Unary { operand, .. }
        | A::ExprKind::Delete(operand)
        | A::ExprKind::Void(operand) => cap_expr(operand, declared, shadow, out),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            cap_expr(cond, declared, shadow, out);
            cap_expr(then_branch, declared, shadow, out);
            cap_expr(else_branch, declared, shadow, out);
        }
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => cap_expr(value, declared, shadow, out),
        A::ExprKind::Box(x) | A::ExprKind::ToObject(x) | A::ExprKind::Coerce { expr: x, .. } => {
            cap_expr(x, declared, shadow, out);
        }
        A::ExprKind::Xml { parts, .. } => {
            for p in parts {
                if let A::XmlPart::Expr(x) = p {
                    cap_expr(x, declared, shadow, out);
                }
            }
        }
        _ => {}
    }
}

fn cap_selector(
    sel: &A::Selector,
    declared: &HashSet<String>,
    shadow: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    match &sel.kind {
        A::SelectorKind::Computed(e) => cap_expr(e, declared, shadow, out),
        A::SelectorKind::Qualified(q) => {
            if let Some(x) = &q.qualifier {
                cap_expr(x, declared, shadow, out);
            }
            if let Some(k) = &q.computed {
                cap_expr(k, declared, shadow, out);
            }
        }
        A::SelectorKind::Descendants(inner) => match &**inner {
            A::SelectorKind::Computed(e) => cap_expr(e, declared, shadow, out),
            A::SelectorKind::Filter(es) => {
                for e in es {
                    cap_expr(e, declared, shadow, out);
                }
            }
            _ => {}
        },
        A::SelectorKind::Filter(es) => {
            for e in es {
                cap_expr(e, declared, shadow, out);
            }
        }
        _ => {}
    }
}
