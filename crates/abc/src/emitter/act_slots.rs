//! Activation slot allocation: parameter/var/function-declaration order.

use super::frame::ActSlot;
use asc_frontend::ast as A;
use std::collections::HashSet;

/// Activation slots of one function: parameters in order, then every
/// `var`/for/for-in binding and named nested function declaration in
/// source order (first declaration wins; nested bodies excluded).
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive declaration walk mirroring the reference slot allocation"
)]
pub(super) fn collect_act_slots(params: &[A::Param], body: &[A::Stmt]) -> Vec<ActSlot> {
    fn push(out: &mut Vec<ActSlot>, seen: &mut HashSet<String>, s: ActSlot) {
        if seen.insert(s.name.clone()) {
            out.push(s);
        }
    }
    fn walk(stmts: &[A::Stmt], out: &mut Vec<ActSlot>, seen: &mut HashSet<String>) {
        for s in stmts {
            match s {
                A::Stmt::Var(v) => {
                    for b in &v.bindings {
                        push(
                            out,
                            seen,
                            ActSlot {
                                name: b.name.clone(),
                                ty: b.ty.clone(),
                                is_fn: false,
                            },
                        );
                    }
                }
                A::Stmt::Function(f) => {
                    if let Some(n) = &f.name {
                        push(
                            out,
                            seen,
                            ActSlot {
                                name: n.clone(),
                                ty: None,
                                is_fn: true,
                            },
                        );
                    }
                }
                A::Stmt::Block(ss) => walk(ss, out, seen),
                A::Stmt::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    walk(std::slice::from_ref(then_branch), out, seen);
                    if let Some(e) = else_branch {
                        walk(std::slice::from_ref(e), out, seen);
                    }
                }
                A::Stmt::While { body, .. }
                | A::Stmt::DoWhile { body, .. }
                | A::Stmt::Labeled { body, .. }
                | A::Stmt::With { body, .. } => walk(std::slice::from_ref(body), out, seen),
                A::Stmt::For { init, body, .. } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        for b in &v.bindings {
                            push(
                                out,
                                seen,
                                ActSlot {
                                    name: b.name.clone(),
                                    ty: b.ty.clone(),
                                    is_fn: false,
                                },
                            );
                        }
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::Stmt::ForIn { binding, body, .. } => {
                    if let A::ForInBinding::Var(v) = binding {
                        for b in &v.bindings {
                            push(
                                out,
                                seen,
                                ActSlot {
                                    name: b.name.clone(),
                                    ty: b.ty.clone(),
                                    is_fn: false,
                                },
                            );
                        }
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::Stmt::Switch { cases, .. } => {
                    for c in cases {
                        walk(&c.body, out, seen);
                    }
                }
                A::Stmt::Try {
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
            },
        );
    }
    walk(body, &mut out, &mut seen);
    out
}
