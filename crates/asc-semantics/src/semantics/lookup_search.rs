//! Semantics: retained-program search helpers for `symbol_at`.
//!
//! Package-table entries store whole-declaration spans (and the
//! items carry only that span plus their file index), so refining a
//! hit to the declaration's name token means finding the matching
//! declaration in the retained programs. These helpers walk
//! statement nesting (package items, blocks, bodies, class members)
//! in source order; expression-nested declarations (function
//! literals) are not descended into.

use ash_asc_parser::ast::{PackageItem, Program, Stmt, StmtKind};

/// First statement in `program` (package items and top-level
/// statements, in source order) for which `pick` returns `Some`.
pub(super) fn find_stmt<'a, T>(
    program: &'a Program,
    pick: impl Fn(&'a Stmt) -> Option<T>,
) -> Option<T> {
    for package in &program.packages {
        for item in &package.items {
            if let PackageItem::Stmt(stmt) = item
                && let Some(found) = find_in_stmt(stmt, &pick)
            {
                return Some(found);
            }
        }
    }
    program
        .statements
        .iter()
        .find_map(|stmt| find_in_stmt(stmt, &pick))
}

fn find_in_stmt<'a, T>(stmt: &'a Stmt, pick: &impl Fn(&'a Stmt) -> Option<T>) -> Option<T> {
    if let Some(found) = pick(stmt) {
        return Some(found);
    }
    for child in child_stmts(stmt) {
        if let Some(found) = find_in_stmt(child, pick) {
            return Some(found);
        }
    }
    None
}

/// Statement lists nested directly inside `stmt`.
fn child_stmts(stmt: &Stmt) -> Vec<&Stmt> {
    match &stmt.kind {
        StmtKind::Block(stmts) => stmts.iter().collect(),
        StmtKind::Class(c) => c.members.iter().collect(),
        StmtKind::Interface(i) => i
            .members
            .iter()
            .filter_map(|m| match m {
                ash_asc_parser::ast::InterfaceMember::Init(stmts) => Some(stmts),
                ash_asc_parser::ast::InterfaceMember::Method { .. } => None,
            })
            .flatten()
            .collect(),
        StmtKind::Function(f) => f
            .body
            .as_ref()
            .map_or_else(Vec::new, |body| body.iter().collect()),
        StmtKind::If {
            then_branch,
            else_branch,
            ..
        } => {
            let mut out = vec![then_branch.as_ref()];
            out.extend(else_branch.iter().map(AsRef::as_ref));
            out
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForIn { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Labeled { body, .. }
        | StmtKind::With { body, .. } => vec![body.as_ref()],
        StmtKind::Switch { cases, .. } => cases.iter().flat_map(|c| c.body.iter()).collect(),
        StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            let mut out = vec![body.as_ref()];
            out.extend(catches.iter().map(|c| c.body.as_ref()));
            out.extend(finally.iter().map(AsRef::as_ref));
            out
        }
        _ => Vec::new(),
    }
}
