//! Activation slot allocation: parameter/var/function-declaration order.

use super::frame::ActSlot;
use asc_parser::ast as A;
use std::collections::HashSet;

/// Activation slots of one function: parameters in order, then every
/// `var`/for/for-in binding and named nested function declaration
/// (first declaration wins; nested bodies excluded). Allocation order
/// mirrors the reference: top-level bindings of the body first (the
/// preprocessing pass), then bindings nested inside blocks in
/// encounter order.
#[allow(
    clippy::too_many_lines,
    clippy::match_same_arms,
    reason = "exhaustive declaration walk mirroring the reference slot allocation"
)]
pub(super) fn collect_act_slots(params: &[A::Param], body: &[A::Stmt]) -> Vec<ActSlot> {
    fn push(out: &mut Vec<ActSlot>, seen: &mut HashSet<String>, s: ActSlot) {
        if seen.insert(s.name.clone()) {
            out.push(s);
        }
    }
    fn push_bindings(
        out: &mut Vec<ActSlot>,
        seen: &mut HashSet<String>,
        bindings: &[A::VarBinding],
    ) {
        for b in bindings {
            push(
                out,
                seen,
                ActSlot {
                    name: b.name.clone(),
                    ty: b.ty.clone(),
                    is_fn: false,
                    is_rest: false,
                },
            );
        }
    }
    fn walk(stmts: &[A::Stmt], out: &mut Vec<ActSlot>, seen: &mut HashSet<String>) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Var(v) => push_bindings(out, seen, &v.bindings),
                A::StmtKind::Function(f) => {
                    if let Some(n) = &f.name {
                        push(
                            out,
                            seen,
                            ActSlot {
                                name: n.clone(),
                                ty: None,
                                is_fn: true,
                                is_rest: false,
                            },
                        );
                    }
                }
                A::StmtKind::Block(ss) => walk(ss, out, seen),
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    walk(std::slice::from_ref(then_branch), out, seen);
                    if let Some(e) = else_branch {
                        walk(std::slice::from_ref(e), out, seen);
                    }
                }
                A::StmtKind::While { body, .. }
                | A::StmtKind::DoWhile { body, .. }
                | A::StmtKind::Labeled { body, .. }
                | A::StmtKind::With { body, .. } => walk(std::slice::from_ref(body), out, seen),
                A::StmtKind::For { init, body, .. } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        for b in &v.bindings {
                            push(
                                out,
                                seen,
                                ActSlot {
                                    name: b.name.clone(),
                                    ty: b.ty.clone(),
                                    is_fn: false,
                                    is_rest: false,
                                },
                            );
                        }
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::ForIn { binding, body, .. } => {
                    if let A::ForInBinding::Var(v) = binding {
                        for b in &v.bindings {
                            push(
                                out,
                                seen,
                                ActSlot {
                                    name: b.name.clone(),
                                    ty: b.ty.clone(),
                                    is_fn: false,
                                    is_rest: false,
                                },
                            );
                        }
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::Switch { cases, .. } => {
                    for c in cases {
                        walk(&c.body, out, seen);
                    }
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    walk(std::slice::from_ref(body), out, seen);
                    for c in catches {
                        walk(std::slice::from_ref(&c.body), out, seen);
                    }
                    if let Some(f) = finally {
                        walk(std::slice::from_ref(f), out, seen);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out: Vec<ActSlot> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for p in params {
        push(
            &mut out,
            &mut seen,
            ActSlot {
                name: p.name.clone(),
                ty: p.ty.clone(),
                is_fn: false,
                is_rest: p.rest,
            },
        );
    }
    // Phase 1: bindings of the body's top-level statement list only
    // (vars, fn decls, for/for-in headers) in source order.
    for s in body {
        match &s.kind {
            A::StmtKind::Var(v) => push_bindings(&mut out, &mut seen, &v.bindings),
            A::StmtKind::Function(f) => {
                if let Some(n) = &f.name {
                    push(
                        &mut out,
                        &mut seen,
                        ActSlot {
                            name: n.clone(),
                            ty: None,
                            is_fn: true,
                            is_rest: false,
                        },
                    );
                }
            }
            A::StmtKind::For {
                init: Some(A::ForInit::Var(v)),
                ..
            } => push_bindings(&mut out, &mut seen, &v.bindings),
            A::StmtKind::ForIn {
                binding: A::ForInBinding::Var(v),
                ..
            } => push_bindings(&mut out, &mut seen, &v.bindings),
            _ => {}
        }
    }
    // Phase 2: everything nested inside blocks, in encounter order.
    walk(body, &mut out, &mut seen);
    out
}
