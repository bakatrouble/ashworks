//! `use namespace` collection for scope-set construction.

use ash_asc_parser::ast as A;

/// `use namespace` names declared in a statement list (any depth,
/// nested function bodies excluded), in document order. The
/// reference collects them function-wide for scope sets, regardless
/// of position relative to the access.
pub(in crate::emitter) fn collect_use_namespaces(stmts: &[A::Stmt]) -> Vec<String> {
    fn walk(stmts: &[A::Stmt], out: &mut Vec<String>) {
        for s in stmts {
            match &s.kind {
                A::StmtKind::UseNamespace { name, .. } => out.push(name.to_string()),
                A::StmtKind::Block(ss) => walk(ss, out),
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    walk(std::slice::from_ref(then_branch), out);
                    if let Some(e) = else_branch {
                        walk(std::slice::from_ref(e), out);
                    }
                }
                A::StmtKind::While { body, .. }
                | A::StmtKind::DoWhile { body, .. }
                | A::StmtKind::For { body, .. }
                | A::StmtKind::ForIn { body, .. }
                | A::StmtKind::With { body, .. }
                | A::StmtKind::Labeled { body, .. } => {
                    walk(std::slice::from_ref(body), out);
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    walk(std::slice::from_ref(body), out);
                    for c in catches {
                        walk(std::slice::from_ref(&c.body), out);
                    }
                    if let Some(f) = finally {
                        walk(std::slice::from_ref(f), out);
                    }
                }
                A::StmtKind::Switch { cases, .. } => {
                    for c in cases {
                        walk(&c.body, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(stmts, &mut out);
    out
}
