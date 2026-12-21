// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement lowering dispatch.

use ash_ast::as2::ast::{self as ast};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use crate::ir::{ExprKind, Stmt};

/// Pre-assigned loop label name (`loop<id>`).
#[expect(dead_code, reason = "used by the constructs slice")]
pub(super) fn loop_name(id: i64) -> String {
    format!("loop{id}")
}

/// Whether the statement renders empty (mirrors the token
/// printer's list filter).
fn stmt_is_empty(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty => true,
        Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
            text.is_empty()
        }
        Stmt::Expr(expr) => matches!(expr.kind, ExprKind::Empty),
        _ => false,
    }
}

fn error_stmt() -> ast::Statement {
    Spanned::new(Span::default(), ast::StatementKind::Error)
}

impl Lower<'_> {
    /// Lower a statement list: empty-rendering statements are
    /// dropped and label-less `goto` bodies spliced in, both
    /// exactly as the token printer lists them.
    pub(crate) fn stmts(&self, stmts: &[Stmt]) -> Vec<ast::Statement> {
        let mut out: Vec<ast::Statement> = Vec::new();
        for stmt in stmts {
            if stmt_is_empty(stmt) {
                continue;
            }
            match stmt {
                Stmt::Goto {
                    label: None,
                    body: Some(body),
                } => {
                    out.extend(self.stmts(body));
                }
                _ => out.push(self.stmt(stmt)),
            }
        }
        out
    }

    /// Lower one IR statement. Constructs without a structural
    /// mapping render through the token printer raw.
    pub(crate) fn stmt(&self, stmt: &Stmt) -> ast::Statement {
        match stmt {
            Stmt::Expr(expr) => Spanned::expr_stmt(self.expr(expr)),
            Stmt::Empty => error_stmt(),
            Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
                ast::Statement::raw_text(text.to_string())
            }
            _ => self.raw_stmt(stmt),
        }
    }
}
