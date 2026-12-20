//! Frame-entry seed collectors for the per-point ident walker
//! (FLEX-341 S1; mirroring the emitter's hoisted-var and
//! activation-slot collection orders).

use asc_parser::ast as A;
use std::collections::HashSet;

/// One frame-entry seed candidate: name, declaring node, written
/// type, and whether it came from a parameter.
pub(crate) type SeedEntry = (String, A::NodeId, Option<A::TypeRef>, bool);

fn push_seed(
    out: &mut Vec<SeedEntry>,
    seen: &mut HashSet<String>,
    name: &str,
    node: A::NodeId,
    ty: Option<&A::TypeRef>,
    is_param: bool,
) {
    if seen.insert(name.to_string()) {
        out.push((name.to_string(), node, ty.cloned(), is_param));
    }
}

/// Typed-only var seed (FLEX-344): the slot-global final typeref is
/// the first non-`*` typeref per name, so an untyped/`*` declaration
/// neither seeds nor occupies the name — a later typed redeclaration
/// still seeds from frame entry.
fn seed_bindings_typed(
    out: &mut Vec<SeedEntry>,
    seen: &mut HashSet<String>,
    bindings: &[A::VarBinding],
) {
    for b in bindings {
        if b.ty.as_ref().is_some_and(|t| !t.is_star()) && seen.insert(b.name.to_string()) {
            out.push((b.name.to_string(), b.id, b.ty.clone(), false));
        }
    }
}

/// Activation-mode typed var seed: like [`seed_bindings_typed`], but
/// an untyped/`*` *parameter* slot also adopts the first typed var
/// typeref (the reference slot is per-name, `FlowAnalyzer.java`
/// `ParameterNode` `:4176` + compatible redeclaration `:3439-3446`).
/// Function-declaration occupation and already-typed slots block.
fn seed_bindings_act(
    out: &mut Vec<SeedEntry>,
    seen: &mut HashSet<String>,
    bindings: &[A::VarBinding],
) {
    for b in bindings {
        let Some(ty) = b.ty.as_ref().filter(|t| !t.is_star()) else {
            continue;
        };
        let name = b.name.as_str();
        if !seen.insert(name.to_string()) {
            let adoptable = !out
                .iter()
                .any(|(n, _, _, is_param)| n == name && !*is_param)
                && out.iter().any(|(n, _, t, is_param)| {
                    n == name && *is_param && t.as_ref().is_none_or(A::TypeRef::is_star)
                });
            if !adoptable {
                continue;
            }
        }
        out.push((name.to_string(), b.id, Some(ty.clone()), false));
    }
}

/// First typed (non-`*`) `var` types in encounter order
/// (register-mode hoisted seeds, mirroring `collect_hoisted_vars`
/// scope and its first-non-null adoption, FLEX-344: function-scoped
/// vars/for/for-in bindings, nested function and class bodies
/// excluded).
pub(crate) fn collect_first_var_tys(stmts: &[A::Stmt]) -> Vec<SeedEntry> {
    fn walk(stmts: &[A::Stmt], out: &mut Vec<SeedEntry>, seen: &mut HashSet<String>) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Var(v) => seed_bindings_typed(out, seen, &v.bindings),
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
                | A::StmtKind::With { body, .. } => {
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::For { init, body, .. } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        seed_bindings_typed(out, seen, &v.bindings);
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::ForIn { binding, body, .. } => {
                    if let A::ForInBinding::Var(v) = binding {
                        seed_bindings_typed(out, seen, &v.bindings);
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
    let mut out = Vec::new();
    walk(stmts, &mut out, &mut HashSet::new());
    out
}

/// Activation-slot seeds in slot order (params, then top-level
/// bindings, then nested bindings in encounter order; first typed
/// declaration wins per name — untyped vars adopt later typed
/// redeclarations and untyped params adopt typed vars, FLEX-344;
/// named function declarations occupy their name with no type),
/// mirroring `collect_act_slots`.
#[expect(
    clippy::match_same_arms,
    reason = "phase-1 binding arms share the seed-bindings body by shape"
)]
pub(crate) fn collect_act_slot_tys(params: &[A::Param], body: &[A::Stmt]) -> Vec<SeedEntry> {
    fn occupy(seen: &mut HashSet<String>, name: &str) {
        seen.insert(name.to_string());
    }
    fn walk(stmts: &[A::Stmt], out: &mut Vec<SeedEntry>, seen: &mut HashSet<String>) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::Var(v) => seed_bindings_act(out, seen, &v.bindings),
                A::StmtKind::Function(f) => {
                    if let Some(n) = &f.name {
                        occupy(seen, n.as_str());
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
                | A::StmtKind::With { body, .. } => {
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::For { init, body, .. } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        seed_bindings_act(out, seen, &v.bindings);
                    }
                    walk(std::slice::from_ref(body), out, seen);
                }
                A::StmtKind::ForIn { binding, body, .. } => {
                    if let A::ForInBinding::Var(v) = binding {
                        seed_bindings_act(out, seen, &v.bindings);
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
    let mut out: Vec<SeedEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for p in params {
        push_seed(
            &mut out,
            &mut seen,
            p.name.as_str(),
            p.id,
            p.ty.as_ref(),
            true,
        );
    }
    // Phase 1: top-level bindings only.
    for s in body {
        match &s.kind {
            A::StmtKind::Var(v) => seed_bindings_act(&mut out, &mut seen, &v.bindings),
            A::StmtKind::Function(f) => {
                if let Some(n) = &f.name {
                    occupy(&mut seen, n.as_str());
                }
            }
            A::StmtKind::For {
                init: Some(A::ForInit::Var(v)),
                ..
            } => seed_bindings_act(&mut out, &mut seen, &v.bindings),
            A::StmtKind::ForIn {
                binding: A::ForInBinding::Var(v),
                ..
            } => seed_bindings_act(&mut out, &mut seen, &v.bindings),
            _ => {}
        }
    }
    // Phase 2: everything nested, in encounter order.
    walk(body, &mut out, &mut seen);
    out
}
