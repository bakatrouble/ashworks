//! Entry-default name collection for activation frames.

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use std::collections::HashSet;

/// All entry-default names for one activation frame: captured by a
/// nested function, touched by an E4X filter, referenced inside a
/// `try` (exception flow can bypass the initializer assignment), or
/// loaded before its declaration point.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::match_same_arms,
    reason = "exhaustive statement/expression walks mirroring the reference AST traversal"
)]
pub(in super::super) fn act_defaults_needed(
    body: &[A::Stmt],
    declared: &HashSet<Symbol>,
    params: &[A::Param],
) -> HashSet<Symbol> {
    fn collect_fn_decls(stmts: &[A::Stmt], out: &mut HashSet<Symbol>) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Function(f) => {
                    if let Some(n) = &f.name {
                        out.insert(*n);
                    }
                }
                A::StmtKind::Block(ss) => collect_fn_decls(ss, out),
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    collect_fn_decls(std::slice::from_ref(then_branch), out);
                    if let Some(e) = else_branch {
                        collect_fn_decls(std::slice::from_ref(e), out);
                    }
                }
                A::StmtKind::While { body, .. }
                | A::StmtKind::DoWhile { body, .. }
                | A::StmtKind::For { body, .. }
                | A::StmtKind::ForIn { body, .. }
                | A::StmtKind::With { body, .. }
                | A::StmtKind::Labeled { body, .. } => {
                    collect_fn_decls(std::slice::from_ref(body), out);
                }
                A::StmtKind::Switch { cases, .. } => {
                    for c in cases {
                        collect_fn_decls(&c.body, out);
                    }
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    collect_fn_decls(std::slice::from_ref(body), out);
                    for c in catches {
                        collect_fn_decls(std::slice::from_ref(&c.body), out);
                    }
                    if let Some(f) = finally {
                        collect_fn_decls(std::slice::from_ref(f), out);
                    }
                }
                _ => {}
            }
        }
    }
    fn collect_fn_value_refs_expr(
        e: &A::Expr,
        fn_decls: &HashSet<Symbol>,
        out: &mut HashSet<Symbol>,
        is_call_callee: bool,
    ) {
        match &e.kind {
            A::ExprKind::Ident(name) => {
                if !is_call_callee && fn_decls.contains(name) {
                    out.insert(*name);
                }
            }
            A::ExprKind::Function(_) => {}
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    collect_fn_value_refs_expr(x, fn_decls, out, false);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    collect_fn_value_refs_expr(v, fn_decls, out, false);
                }
            }
            A::ExprKind::Member { base, selector } => {
                collect_fn_value_refs_expr(base, fn_decls, out, false);
                if let A::SelectorKind::Computed(x) = &selector.kind {
                    collect_fn_value_refs_expr(x, fn_decls, out, false);
                }
                if let A::SelectorKind::Filter(es) = &selector.kind {
                    for x in es {
                        collect_fn_value_refs_expr(x, fn_decls, out, false);
                    }
                }
            }
            A::ExprKind::Qualified(q) => {
                if let Some(x) = &q.qualifier {
                    collect_fn_value_refs_expr(x, fn_decls, out, false);
                }
                if let Some(x) = &q.computed {
                    collect_fn_value_refs_expr(x, fn_decls, out, false);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                collect_fn_value_refs_expr(callee, fn_decls, out, true);
                for a in args {
                    collect_fn_value_refs_expr(a, fn_decls, out, false);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                collect_fn_value_refs_expr(target, fn_decls, out, false);
                collect_fn_value_refs_expr(value, fn_decls, out, false);
            }
            A::ExprKind::Binary { left, right, .. } => {
                collect_fn_value_refs_expr(left, fn_decls, out, false);
                collect_fn_value_refs_expr(right, fn_decls, out, false);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => {
                collect_fn_value_refs_expr(operand, fn_decls, out, false);
            }
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                collect_fn_value_refs_expr(cond, fn_decls, out, false);
                collect_fn_value_refs_expr(then_branch, fn_decls, out, false);
                collect_fn_value_refs_expr(else_branch, fn_decls, out, false);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => {
                collect_fn_value_refs_expr(value, fn_decls, out, false);
            }
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => {
                collect_fn_value_refs_expr(x, fn_decls, out, false);
            }
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        collect_fn_value_refs_expr(x, fn_decls, out, false);
                    }
                }
            }
            A::ExprKind::Vector { items, .. } => {
                for x in items {
                    collect_fn_value_refs_expr(x, fn_decls, out, false);
                }
            }
            _ => {}
        }
    }
    fn collect_fn_value_refs_stmts(
        stmts: &[A::Stmt],
        fn_decls: &HashSet<Symbol>,
        out: &mut HashSet<Symbol>,
    ) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Var(v) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            collect_fn_value_refs_expr(e, fn_decls, out, false);
                        }
                    }
                }
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e) => {
                    collect_fn_value_refs_expr(e, fn_decls, out, false);
                }
                A::StmtKind::Block(ss) => collect_fn_value_refs_stmts(ss, fn_decls, out),
                A::StmtKind::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    collect_fn_value_refs_expr(cond, fn_decls, out, false);
                    collect_fn_value_refs_stmts(std::slice::from_ref(then_branch), fn_decls, out);
                    if let Some(e) = else_branch {
                        collect_fn_value_refs_stmts(std::slice::from_ref(e), fn_decls, out);
                    }
                }
                A::StmtKind::While { cond, body, .. } | A::StmtKind::DoWhile { cond, body, .. } => {
                    collect_fn_value_refs_expr(cond, fn_decls, out, false);
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
                }
                A::StmtKind::For {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    if let Some(i) = init {
                        match i {
                            A::ForInit::Expr(e) => {
                                collect_fn_value_refs_expr(e, fn_decls, out, false);
                            }
                            A::ForInit::Var(v) => {
                                for b in &v.bindings {
                                    if let Some(e) = &b.init {
                                        collect_fn_value_refs_expr(e, fn_decls, out, false);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(c) = cond {
                        collect_fn_value_refs_expr(c, fn_decls, out, false);
                    }
                    if let Some(u) = step {
                        collect_fn_value_refs_expr(u, fn_decls, out, false);
                    }
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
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
                                if let Some(e) = &b.init {
                                    collect_fn_value_refs_expr(e, fn_decls, out, false);
                                }
                            }
                        }
                        A::ForInBinding::Expr(e) => {
                            collect_fn_value_refs_expr(e, fn_decls, out, false);
                        }
                    }
                    collect_fn_value_refs_expr(target, fn_decls, out, false);
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
                }
                A::StmtKind::Switch { scrutinee, cases } => {
                    collect_fn_value_refs_expr(scrutinee, fn_decls, out, false);
                    for c in cases {
                        if let Some(e) = &c.value {
                            collect_fn_value_refs_expr(e, fn_decls, out, false);
                        }
                        collect_fn_value_refs_stmts(&c.body, fn_decls, out);
                    }
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
                    for c in catches {
                        collect_fn_value_refs_stmts(std::slice::from_ref(&c.body), fn_decls, out);
                    }
                    if let Some(f) = finally {
                        collect_fn_value_refs_stmts(std::slice::from_ref(f), fn_decls, out);
                    }
                }
                A::StmtKind::With { target, body } => {
                    collect_fn_value_refs_expr(target, fn_decls, out, false);
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
                }
                A::StmtKind::Labeled { body, .. } => {
                    collect_fn_value_refs_stmts(std::slice::from_ref(body), fn_decls, out);
                }
                _ => {}
            }
        }
    }
    let mut fn_decls = HashSet::new();
    collect_fn_decls(body, &mut fn_decls);
    let mut fn_val_refs = HashSet::new();
    collect_fn_value_refs_stmts(body, &fn_decls, &mut fn_val_refs);
    let mut out = super::super::capture::captured_var_names(body, declared);
    out.extend(super::super::act_defaults_scan::filter_default_names(
        body, declared,
    ));
    out.extend(super::super::act_defaults_scan::flip_default_names(
        body, declared,
    ));
    // Function declarations get entry defaults only for value
    // references (`fn_val_refs` below): the hoisted assignment covers
    // callee loads before the decl and loads inside `try` bodies, so
    // the try/use-before-decl rules exclude them.
    out.extend(
        super::super::act_defaults_scan::try_default_names(body, declared)
            .difference(&fn_decls)
            .copied(),
    );
    out.extend(
        super::super::act_defaults_scan::use_before_decl_names(body, declared, params)
            .difference(&fn_decls)
            .copied(),
    );
    out.extend(fn_val_refs);
    out
}
