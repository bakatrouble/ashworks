// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement lowering dispatch.

use ash_ast::as2::ast::{self as ast};
use ash_ast::as2::span::{Span, Spanned};

use crate::token_render::as2_parsed_stmt;

use super::Lower;
use crate::ir::{ExprKind, Stmt};

/// Pre-assigned loop label name (`loop<id>`).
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
    #[must_use]
    pub fn stmts(&self, stmts: &[Stmt]) -> Vec<ast::Statement> {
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
    #[must_use]
    pub fn stmt(&self, stmt: &Stmt) -> ast::Statement {
        match stmt {
            Stmt::Expr(expr) => self.expr_stmt(stmt, expr),
            Stmt::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared,
            } => {
                if *declared {
                    self.declared_local_stmt(
                        stmt,
                        *reg,
                        value.as_ref(),
                        compound_op
                            .as_deref()
                            .map(|op| (op, compound_value.as_ref())),
                        ty.as_ref(),
                    )
                } else {
                    match self.assign_local(
                        *reg,
                        value.as_ref(),
                        compound_op
                            .as_deref()
                            .map(|op| (op, compound_value.as_ref())),
                        ty.as_ref(),
                        *hide_value,
                    ) {
                        Some(expr) => Spanned::expr_stmt(expr),
                        None => self.raw_stmt(stmt),
                    }
                }
            }
            Stmt::Assign {
                target,
                value,
                compound,
                ty,
                declared,
            } => {
                if *declared {
                    self.declared_assign_stmt(
                        stmt,
                        target,
                        value.as_ref(),
                        compound.as_deref().map(|op| (op, value.as_ref())),
                        ty.as_ref(),
                    )
                } else if self.is_self_slot_assign(target, value.as_ref(), compound.as_deref()) {
                    error_stmt()
                } else {
                    match self.assign(target, value.as_ref(), compound.as_deref(), ty.as_ref()) {
                        Some(expr) => Spanned::expr_stmt(expr),
                        None => self.raw_stmt(stmt),
                    }
                }
            }
            Stmt::TempDecl { header, value, .. } => self.temp_decl_stmt(stmt, header, Some(value)),
            Stmt::Push { value, as_comment } => {
                if *as_comment {
                    Spanned::expr_stmt(value.as_ref().map_or_else(
                        || ast::Expr::placeholder(String::new()),
                        |v| self.try_expr(v, "", false),
                    ))
                } else {
                    Spanned::expr_stmt(ast::Expr::pseudo_call(
                        "§§push",
                        value.iter().map(|v| self.try_expr(v, "", false)).collect(),
                    ))
                }
            }
            Stmt::Pop(resolved, _) => Spanned::expr_stmt(self.pop_expr(resolved.as_ref())),
            Stmt::TempAssign { index, value } => Spanned::expr_stmt(ast::Expr::binary(
                ast::BinaryOperator::Assign,
                ast::Expr::ident(format!("_temp_{index}")),
                value
                    .as_ref()
                    .map_or_else(|| ast::Expr::placeholder(String::new()), |v| self.expr(v)),
            )),
            _ => self.control_flow_stmt(stmt),
        }
    }

    /// Second dispatch group of [`Self::stmt`].
    fn control_flow_stmt(&self, stmt: &Stmt) -> ast::Statement {
        match stmt {
            Stmt::If {
                cond, then_, els, ..
            } => self.if_stmt(cond, then_, els),
            Stmt::While {
                cond, body, label, ..
            }
            | Stmt::UniversalLoop {
                cond, body, label, ..
            } => self.while_stmt(cond, body, *label),
            Stmt::DoWhile {
                body, cond, label, ..
            } => self.do_while_stmt(body, cond, *label),
            Stmt::For {
                init,
                cond,
                step,
                body,
                label,
                ..
            } => self.for_stmt(init, cond, step, body, *label),
            Stmt::ForIn {
                each,
                expr,
                body,
                label,
                ..
            } => self.for_in_stmt(stmt, *each, expr, body, *label),
            Stmt::Switch {
                scrutinee,
                cases,
                label,
                ..
            } => self.switch_stmt(scrutinee, cases, *label),
            Stmt::Try {
                body,
                catches,
                finally,
            } => self.try_stmt(stmt, body, catches, finally.as_deref()),
            Stmt::With { target, body } => self.with_stmt(target, body),
            Stmt::Block(body) => Spanned::block(self.stmts(body)),
            Stmt::Empty => error_stmt(),
            Stmt::Comment(text) => {
                let comment = if text.starts_with("//") || text.starts_with("/*") {
                    text.to_string()
                } else {
                    format!("//{text}")
                };
                Spanned::new(Span::default(), ast::StatementKind::Comment(comment))
            }
            Stmt::Text(text, semi) => as2_parsed_stmt(text, *semi)
                .unwrap_or_else(|| ast::Statement::placeholder(text.to_string())),
            Stmt::ScriptEnd(text) => as2_parsed_stmt(text, true)
                .unwrap_or_else(|| ast::Statement::placeholder(text.to_string())),
            Stmt::CapturedDecl { text, semi, .. } => as2_parsed_stmt(text, *semi)
                .unwrap_or_else(|| ast::Statement::placeholder(text.to_string())),
            Stmt::Label(text) => Spanned::labeled(text.to_string(), error_stmt()),
            Stmt::Return(value) => {
                if value
                    .as_ref()
                    .is_some_and(|v| matches!(v.kind, ExprKind::Paren(_) | ExprKind::Comma(_)))
                {
                    // The AS2 return printer parenthesizes a
                    // lone `Parenthesis` value a second time.
                    self.raw_stmt(stmt)
                } else {
                    Spanned::new(
                        Span::default(),
                        ast::StatementKind::Return(
                            value.as_ref().map(|v| self.expr(v)).into_iter().collect(),
                        ),
                    )
                }
            }
            Stmt::Throw(value) => Spanned::new(
                Span::default(),
                ast::StatementKind::Throw(vec![self.expr(value)]),
            ),
            _ => self.declaration_and_goto_stmt(stmt),
        }
    }

    /// Third dispatch group of [`Self::stmt`].
    fn declaration_and_goto_stmt(&self, stmt: &Stmt) -> ast::Statement {
        match stmt {
            Stmt::Break {
                label,
                script_end_return,
                ..
            } => {
                if *script_end_return {
                    Spanned::new(Span::default(), ast::StatementKind::Return(Vec::new()))
                } else {
                    Spanned::new(
                        Span::default(),
                        ast::StatementKind::Break(label.map(loop_name)),
                    )
                }
            }
            Stmt::Continue { label, .. } => Spanned::new(
                Span::default(),
                ast::StatementKind::Continue(label.map(loop_name)),
            ),
            Stmt::Goto { label, body } => match (body, label) {
                (Some(body), Some(label)) => {
                    Spanned::labeled(label.to_string(), Spanned::block(self.stmts(body)))
                }
                (Some(body), None) => Spanned::block(self.stmts(body)),
                (None, label) => Spanned::expr_stmt(ast::Expr::pseudo_call(
                    "§§goto",
                    label
                        .iter()
                        .map(|l| ast::Expr::ident(l.to_string()))
                        .collect(),
                )),
            },
            Stmt::As2ForIn {
                define,
                variable,
                obj,
                body,
                label,
            } => self.as2_for_in_stmt(stmt, *define, variable.as_ref(), obj, body, *label),
            Stmt::As2IfFrameLoaded { frame, body, .. } => self.if_frame_loaded_stmt(frame, body),
            Stmt::As2TellTarget { target, body } => self.tell_target_stmt(target, body),
            _ => self.raw_stmt(stmt),
        }
    }
}
