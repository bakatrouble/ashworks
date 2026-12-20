// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement lowering dispatch.

use ash_asc_parser::ast::{self as ast};
use ash_ids::Symbol;

use super::Lower;
use crate::ir::{ExprKind, Stmt};

/// Pre-assigned loop label name (`loop<id>`).
fn loop_symbol(id: i64) -> Symbol {
    Symbol::intern(&format!("loop{id}"))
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

impl Lower<'_> {
    /// Lower a statement list: empty-rendering statements are
    /// dropped and label-less `goto` bodies spliced in, both
    /// exactly as the token printer lists them.
    pub(crate) fn stmts(&self, stmts: &[Stmt]) -> Vec<ast::Stmt> {
        let mut out: Vec<ast::Stmt> = Vec::new();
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
                Stmt::As3InlineBody(body) => {
                    // Spliced with the enclosing context for now;
                    // the declaration slice resolves the body's
                    // own naming context.
                    out.extend(self.stmts(&body.body.stmts));
                }
                _ => out.push(self.stmt(stmt)),
            }
        }
        out
    }

    /// Lower one IR statement. Constructs without a structural
    /// mapping yet render through the token printer raw.
    pub(crate) fn stmt(&self, stmt: &Stmt) -> ast::Stmt {
        match stmt {
            Stmt::Expr(expr) => ast::Stmt::new(ast::StmtKind::Expr(self.expr(expr))),
            Stmt::Block(body) => ast::Stmt::new(ast::StmtKind::Block(self.stmts(body))),
            Stmt::Empty => ast::Stmt::new(ast::StmtKind::Empty),
            Stmt::Comment(text) => {
                let comment = if text.starts_with("//") {
                    text.to_string()
                } else {
                    format!("//{text}")
                };
                ast::Stmt::new(ast::StmtKind::Comment(comment))
            }
            Stmt::Text(text, _) | Stmt::ScriptEnd(text) | Stmt::CapturedDecl { text, .. } => {
                ast::Stmt::new(ast::StmtKind::RawText(text.to_string()))
            }
            Stmt::Label(text) => ast::Stmt::new(ast::StmtKind::Labeled {
                label: Symbol::intern(text),
                body: Box::new(ast::Stmt::new(ast::StmtKind::Empty)),
            }),
            Stmt::Return(value) => ast::Stmt::new(ast::StmtKind::Return {
                expr: value.as_ref().map(|v| self.expr(v)),
                span: ash_asc_parser::lexer::Span::ZERO,
            }),
            Stmt::Throw(value) => ast::Stmt::new(ast::StmtKind::Throw(self.expr(value))),
            Stmt::Break {
                label,
                script_end_return,
                ..
            } => {
                if *script_end_return {
                    ast::Stmt::new(ast::StmtKind::Return {
                        expr: None,
                        span: ash_asc_parser::lexer::Span::ZERO,
                    })
                } else {
                    ast::Stmt::new(ast::StmtKind::Break {
                        label: label.map(loop_symbol),
                        span: ash_asc_parser::lexer::Span::ZERO,
                    })
                }
            }
            Stmt::Continue { label, .. } => ast::Stmt::new(ast::StmtKind::Continue {
                label: label.map(loop_symbol),
                span: ash_asc_parser::lexer::Span::ZERO,
            }),
            Stmt::Goto { label, body } => match (body, label) {
                (Some(body), Some(label)) => ast::Stmt::new(ast::StmtKind::Labeled {
                    label: Symbol::intern(label),
                    body: Box::new(ast::Stmt::new(ast::StmtKind::Block(self.stmts(body)))),
                }),
                (Some(body), None) => ast::Stmt::new(ast::StmtKind::Block(self.stmts(body))),
                (None, label) => ast::Stmt::new(ast::StmtKind::Expr(ast::Expr::spanless(
                    ast::ExprKind::PseudoCall {
                        name: "§§goto".to_string(),
                        args: label
                            .iter()
                            .map(|l| ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(l))))
                            .collect(),
                    },
                ))),
            },
            _ => self.raw_stmt(stmt),
        }
    }
}
