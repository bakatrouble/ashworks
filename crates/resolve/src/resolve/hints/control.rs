//! Branching/looping statement walk for source-path pull hints (split out
//! so the statement walker stays under the complexity cap).

use ash_asc_parser::ast::{ForInBinding, ForInit, Stmt, StmtKind};

use super::SourceHints;
use super::scan::{scan_binding, scan_block, scan_catch, scan_expr, scan_stmt};

/// Branching/looping statements (behavior is unchanged).
pub(super) fn scan_control(stmt: &Stmt, hints: &mut SourceHints) {
    match &stmt.kind {
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            scan_expr(cond, hints);
            scan_stmt(then_branch, hints);
            if let Some(other) = else_branch {
                scan_stmt(other, hints);
            }
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
            scan_expr(cond, hints);
            scan_stmt(body, hints);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(ForInit::Var(def)) => {
                    for binding in &def.bindings {
                        scan_binding(binding, hints);
                    }
                }
                Some(ForInit::Expr(expr)) => scan_expr(expr, hints),
                None => {}
            }
            if let Some(cond) = cond {
                scan_expr(cond, hints);
            }
            if let Some(step) = step {
                scan_expr(step, hints);
            }
            scan_stmt(body, hints);
        }
        StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                ForInBinding::Var(def) => {
                    for b in &def.bindings {
                        scan_binding(b, hints);
                    }
                }
                ForInBinding::Expr(expr) => scan_expr(expr, hints),
            }
            scan_expr(target, hints);
            scan_stmt(body, hints);
        }
        StmtKind::Switch { scrutinee, cases } => {
            scan_expr(scrutinee, hints);
            for case in cases {
                if let Some(value) = &case.value {
                    scan_expr(value, hints);
                }
                scan_block(&case.body, hints);
            }
        }
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            scan_stmt(body, hints);
            for catch in catches {
                scan_catch(catch, hints);
            }
            if let Some(last) = finally {
                scan_stmt(last, hints);
            }
        }
        _ => {}
    }
}
