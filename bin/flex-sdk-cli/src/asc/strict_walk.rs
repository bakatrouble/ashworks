//! Scoped statement/expression walk for the strict-call scan
//! (`strict_calls`): lexical scopes are pushed per function,
//! class, and catch clause; hoisted vars are pre-collected by
//! the caller-visible helpers in `strict_calls`.

use std::collections::BTreeSet;

use asc_frontend::ast::{Expr, ExprKind, FunctionDef, Stmt, StmtKind, XmlPart};

use crate::asc::compile::source_line;
use crate::asc::report::DiagRow;
use crate::asc::strict_calls::{
    hoisted_vars, is_defined, walk_class, walk_for, walk_for_in, walk_interface, walk_try,
};

fn walk_function(
    def: &FunctionDef,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    let mut scope: BTreeSet<String> = def
        .sig
        .params
        .iter()
        .map(|param| param.name.to_string())
        .collect();
    if let Some(name) = &def.name {
        scope.insert(name.to_string());
    }
    if let Some(body) = &def.body {
        hoisted_vars(body, &mut scope);
    }
    scopes.push(scope);
    for param in &def.sig.params {
        if let Some(default) = &param.default {
            walk_expr(default, scopes, file, text, true, rows);
        }
    }
    if let Some(body) = &def.body {
        walk_stmts(body, scopes, file, text, true, rows);
    }
    scopes.pop();
}

pub(crate) fn walk_var_inits(
    def: &asc_frontend::ast::VarDef,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    for binding in &def.bindings {
        if let Some(init) = &binding.init {
            walk_expr(init, scopes, file, text, in_function, rows);
        }
    }
}

pub(crate) fn declare_var(def: &asc_frontend::ast::VarDef, scopes: &mut [BTreeSet<String>]) {
    if let Some(scope) = scopes.last_mut() {
        for binding in &def.bindings {
            scope.insert(binding.name.to_string());
        }
    }
}

pub(crate) fn walk_stmts(
    stmts: &[Stmt],
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    for stmt in stmts {
        walk_stmt(stmt, scopes, file, text, in_function, rows);
    }
}

#[allow(
    clippy::cognitive_complexity,
    clippy::match_same_arms,
    reason = "one match over the Stmt variants is the walk itself; several arms share the walk_expr body"
)]
pub(crate) fn walk_stmt(
    stmt: &Stmt,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    match &stmt.kind {
        StmtKind::Block(inner) => walk_stmts(inner, scopes, file, text, in_function, rows),
        StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
            walk_expr(expr, scopes, file, text, in_function, rows);
        }
        StmtKind::Var(def) => {
            walk_var_inits(def, scopes, file, text, in_function, rows);
            declare_var(def, scopes);
        }
        StmtKind::Function(def) => walk_function(def, scopes, file, text, rows),
        StmtKind::Class(def) => walk_class(def, scopes, file, text, in_function, rows),
        StmtKind::Interface(def) => walk_interface(def, scopes, file, text, in_function, rows),
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, scopes, file, text, in_function, rows);
            walk_stmt(then_branch, scopes, file, text, in_function, rows);
            if let Some(else_branch) = else_branch {
                walk_stmt(else_branch, scopes, file, text, in_function, rows);
            }
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
            walk_expr(cond, scopes, file, text, in_function, rows);
            walk_stmt(body, scopes, file, text, in_function, rows);
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            walk_for(
                init.as_ref(),
                cond.as_ref(),
                step.as_ref(),
                body,
                scopes,
                file,
                text,
                in_function,
                rows,
            );
        }
        StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            walk_for_in(binding, target, body, scopes, file, text, in_function, rows);
        }
        StmtKind::Switch { scrutinee, cases } => {
            walk_expr(scrutinee, scopes, file, text, in_function, rows);
            for case in cases {
                if let Some(value) = &case.value {
                    walk_expr(value, scopes, file, text, in_function, rows);
                }
                walk_stmts(&case.body, scopes, file, text, in_function, rows);
            }
        }
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            walk_try(
                body,
                catches,
                finally.as_deref(),
                scopes,
                file,
                text,
                in_function,
                rows,
            );
        }
        StmtKind::With { target, body } => {
            walk_expr(target, scopes, file, text, in_function, rows);
            walk_stmt(body, scopes, file, text, in_function, rows);
        }
        StmtKind::Labeled { body, .. } => walk_stmt(body, scopes, file, text, in_function, rows),
        StmtKind::Return {
            expr: Some(expr), ..
        } => walk_expr(expr, scopes, file, text, in_function, rows),
        StmtKind::NamespaceDef {
            value: Some(expr), ..
        } => {
            walk_expr(expr, scopes, file, text, in_function, rows);
        }
        _ => {}
    }
}

fn check_callee(
    callee: &Expr,
    scopes: &[BTreeSet<String>],
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    if let ExprKind::Ident(name) = &callee.kind
        && !is_defined(scopes, name)
    {
        rows.push((
            DiagRow::new(
                Some(1180),
                format!("Call to a possibly undefined method {name}."),
                file,
                callee.span,
                &source_line(text, callee.span.line),
            )
            .with_arg1(name),
            in_function,
        ));
    }
}

#[allow(
    clippy::match_same_arms,
    reason = "several ExprKind arms share the single-child walk body"
)]
pub(crate) fn walk_expr(
    expr: &Expr,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    match &expr.kind {
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            check_callee(callee, scopes, file, text, in_function, rows);
            walk_expr(callee, scopes, file, text, in_function, rows);
            for arg in args {
                walk_expr(arg, scopes, file, text, in_function, rows);
            }
        }
        ExprKind::Function(def) => walk_function(def, scopes, file, text, rows),
        ExprKind::Member { base, .. } => walk_expr(base, scopes, file, text, in_function, rows),
        ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                walk_expr(item, scopes, file, text, in_function, rows);
            }
        }
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                walk_expr(value, scopes, file, text, in_function, rows);
            }
        }
        ExprKind::Xml { parts, .. } => {
            for part in parts {
                if let XmlPart::Expr(inner) = part {
                    walk_expr(inner, scopes, file, text, in_function, rows);
                }
            }
        }
        ExprKind::Vector { items, .. } => {
            for item in items {
                walk_expr(item, scopes, file, text, in_function, rows);
            }
        }
        ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Delete(inner)
        | ExprKind::Void(inner) => walk_expr(inner, scopes, file, text, in_function, rows),
        ExprKind::Coerce { expr: inner, .. } => {
            walk_expr(inner, scopes, file, text, in_function, rows);
        }
        ExprKind::Assign { target, value, .. } => {
            walk_expr(target, scopes, file, text, in_function, rows);
            walk_expr(value, scopes, file, text, in_function, rows);
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, scopes, file, text, in_function, rows);
            walk_expr(right, scopes, file, text, in_function, rows);
        }
        ExprKind::Unary { operand, .. } => {
            walk_expr(operand, scopes, file, text, in_function, rows);
        }
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, scopes, file, text, in_function, rows);
            walk_expr(then_branch, scopes, file, text, in_function, rows);
            walk_expr(else_branch, scopes, file, text, in_function, rows);
        }
        ExprKind::As { value, .. }
        | ExprKind::Is { value, .. }
        | ExprKind::InstanceOf { value, .. } => {
            walk_expr(value, scopes, file, text, in_function, rows);
        }
        _ => {}
    }
}
