//! Default immutable statement/program walk: every [`StmtKind`]
//! variant, explicitly, in source order.

use super::Visit;
use crate::as3::ast::{Program, Stmt, StmtKind};

/// Walk a whole compilation unit: packages (in order), then
/// script-level statements.
pub fn walk_program<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Program) {
    for package in &node.packages {
        v.visit_package(package);
    }
    for stmt in &node.statements {
        v.visit_stmt(stmt);
    }
}

/// Walk one statement by kind.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per statement kind; exhaustive walk"
)]
pub fn walk_stmt<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Stmt) {
    match &node.kind {
        StmtKind::Block(stmts) => {
            for stmt in stmts {
                v.visit_stmt(stmt);
            }
        }
        StmtKind::Empty
        | StmtKind::Include(_)
        | StmtKind::UsePragma(_)
        | StmtKind::BinaryDef(_)
        | StmtKind::UseNamespace { .. }
        | StmtKind::Break { .. }
        | StmtKind::Continue { .. }
        | StmtKind::RawText(_)
        | StmtKind::Placeholder(_)
        | StmtKind::Comment(_)
        | StmtKind::Error(_) => {}
        StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
            v.visit_expr(expr);
        }
        StmtKind::Var(var_def) => v.visit_var_def(var_def),
        StmtKind::Function(function) => v.visit_function_def(function),
        StmtKind::Class(class) => v.visit_class_def(class),
        StmtKind::Interface(interface) => v.visit_interface_def(interface),
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            v.visit_expr(cond);
            v.visit_stmt(then_branch);
            if let Some(other) = else_branch {
                v.visit_stmt(other);
            }
        }
        StmtKind::While { cond, body } => {
            v.visit_expr(cond);
            v.visit_stmt(body);
        }
        StmtKind::DoWhile { body, cond } => {
            v.visit_stmt(body);
            v.visit_expr(cond);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            if let Some(init) = init {
                v.visit_for_init(init);
            }
            if let Some(cond) = cond {
                v.visit_expr(cond);
            }
            if let Some(step) = step {
                v.visit_expr(step);
            }
            v.visit_stmt(body);
        }
        StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            v.visit_for_in_binding(binding);
            v.visit_expr(target);
            v.visit_stmt(body);
        }
        StmtKind::Switch { scrutinee, cases } => {
            v.visit_expr(scrutinee);
            for case in cases {
                v.visit_case(case);
            }
        }
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            v.visit_stmt(body);
            for catch in catches {
                v.visit_catch(catch);
            }
            if let Some(finally) = finally {
                v.visit_stmt(finally);
            }
        }
        StmtKind::Return { expr, .. } => {
            if let Some(expr) = expr {
                v.visit_expr(expr);
            }
        }
        StmtKind::Labeled { body, .. } => v.visit_stmt(body),
        StmtKind::Import(import) => v.visit_import(import),
        StmtKind::SuperCall { args, .. } => {
            for arg in args {
                v.visit_expr(arg);
            }
        }
        StmtKind::With { target, body } => {
            v.visit_expr(target);
            v.visit_stmt(body);
        }
        StmtKind::NamespaceDef {
            metadata, value, ..
        } => {
            for meta in metadata {
                v.visit_meta_data(meta);
            }
            if let Some(value) = value {
                v.visit_expr(value);
            }
        }
    }
}
