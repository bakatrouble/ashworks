//! Control-flow termination check for the function epilogue.

use ash_asc_parser::ast as A;

/// No dead epilogue after a terminating statement (`return`, `throw`,
/// or an `if/else` whose both arms terminate), like ASC.
#[must_use]
pub(super) fn terminates(s: &A::Stmt) -> bool {
    match &s.kind {
        A::StmtKind::Return { .. } | A::StmtKind::Throw(_) => true,
        A::StmtKind::Block(v) => v.last().is_some_and(terminates),
        A::StmtKind::If {
            then_branch: t,
            else_branch: e,
            ..
        } => terminates(t) && e.as_deref().is_some_and(terminates),
        _ => false,
    }
}
