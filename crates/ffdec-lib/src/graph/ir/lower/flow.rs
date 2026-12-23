// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flow-control lowering: if/loops/switch/try/with, mirroring
//! the token printer's condition lists, Boolean coercion of
//! trailing conditions, and clause assembly.

use ash_ast::as3::ast::{self as ast};
use ash_ids::Symbol;

use super::Lower;
use super::stmt::loop_symbol;
use crate::graph::ir::shape::{self, WrapSide};
use crate::graph::ir::{BinOp, Catch, ExprKind, ExprRef, Stmt, SwitchCase};

impl Lower<'_> {
    /// `label: stmt` when the loop carries a label.
    pub(super) fn labeled(label: Option<i64>, stmt: ast::Stmt) -> ast::Stmt {
        match label {
            Some(id) => ast::Stmt::new(ast::StmtKind::Labeled {
                label: loop_symbol(id),
                body: Box::new(stmt),
            }),
            None => stmt,
        }
    }

    /// Braced block statement around a lowered list.
    fn block(&self, stmts: &[Stmt]) -> ast::Stmt {
        ast::Stmt::new(ast::StmtKind::Block(self.stmts(stmts)))
    }

    /// Comma-joined condition list as one expression: the
    /// last item lowered as a Boolean; several items become a
    /// parenthesized comma expression.
    fn cond_list(&self, cond: &[ExprRef]) -> ast::Expr {
        let last = cond.len().saturating_sub(1);
        let items: Vec<ast::Expr> = cond
            .iter()
            .enumerate()
            .filter(|(_, item)| !matches!(item.kind, ExprKind::Empty))
            .map(|(index, item)| {
                if index == last {
                    self.bool_expr(item)
                } else {
                    self.expr(item)
                }
            })
            .collect();
        expr_or_paren(items)
    }

    /// For-header expression list (`None` when empty, a bare
    /// expression for one item, a comma `Paren` for several).
    fn expr_list(&self, items: &[ExprRef]) -> Option<ast::Expr> {
        let items: Vec<ast::Expr> = items
            .iter()
            .filter(|item| !matches!(item.kind, ExprKind::Empty))
            .map(|item| self.expr(item))
            .collect();
        match items.len() {
            0 => None,
            _ => Some(expr_or_paren(items)),
        }
    }

    /// `if (cond) { then } [else …]` with else-if chains kept
    /// unbraced, as the token printer prints them.
    pub(super) fn if_stmt(&self, cond: &ExprRef, then_: &[Stmt], els: &[Stmt]) -> ast::Stmt {
        let else_branch = match els {
            [] => None,
            [
                Stmt::If {
                    cond: inner_cond,
                    then_: inner_then,
                    els: inner_els,
                    ..
                },
            ] => Some(Box::new(self.if_stmt(inner_cond, inner_then, inner_els))),
            _ => Some(Box::new(self.block(els))),
        };
        ast::Stmt::new(ast::StmtKind::If {
            cond: self.bool_expr(cond),
            then_branch: Box::new(self.block(then_)),
            else_branch,
        })
    }

    /// While/universal loop statement.
    pub(super) fn while_stmt(
        &self,
        cond: &[ExprRef],
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Stmt {
        Self::labeled(
            label,
            ast::Stmt::new(ast::StmtKind::While {
                cond: self.cond_list(cond),
                body: Box::new(self.block(body)),
            }),
        )
    }

    /// Do-while loop statement.
    pub(super) fn do_while_stmt(
        &self,
        body: &[Stmt],
        cond: &[ExprRef],
        label: Option<i64>,
    ) -> ast::Stmt {
        Self::labeled(
            label,
            ast::Stmt::new(ast::StmtKind::DoWhile {
                body: Box::new(self.block(body)),
                cond: self.cond_list(cond),
            }),
        )
    }

    /// Classic `for` loop statement.
    pub(super) fn for_stmt(
        &self,
        init: &[ExprRef],
        cond: &ExprRef,
        step: &[ExprRef],
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Stmt {
        Self::labeled(
            label,
            ast::Stmt::new(ast::StmtKind::For {
                init: self.expr_list(init).map(ast::ForInit::Expr),
                cond: Some(self.bool_expr(cond)),
                step: self.expr_list(step),
                body: Box::new(self.block(body)),
            }),
        )
    }

    /// `for ([each] binding in collection)` from the `in`
    /// binary expression (raw fallback for non-`in` forms).
    pub(super) fn for_in_stmt(
        &self,
        whole: &Stmt,
        each: bool,
        expr: &ExprRef,
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Stmt {
        let ExprKind::Binary {
            op: BinOp::In,
            left,
            right,
            ..
        } = &expr.kind
        else {
            let _ = whole;
            return Self::labeled(
                label,
                ast::Stmt::new(ast::StmtKind::Placeholder(format!(
                    "for ({}) {}",
                    Self::render_expr(&self.expr(expr)),
                    super::print_stmts(vec![self.block(body)])
                ))),
            );
        };
        let prec = shape::binop_prec(BinOp::In);
        Self::labeled(
            label,
            ast::Stmt::new(ast::StmtKind::ForIn {
                each,
                binding: ast::ForInBinding::Expr(self.wrapped(left, prec, WrapSide::Left)),
                target: self.wrapped(right, prec, WrapSide::Right),
                body: Box::new(self.block(body)),
            }),
        )
    }

    /// Switch statement: multi-value cases expand to one case
    /// per value, the body carried by the last.
    pub(super) fn switch_stmt(
        &self,
        scrutinee: &ExprRef,
        cases: &[SwitchCase],
        label: Option<i64>,
    ) -> ast::Stmt {
        let mut flat: Vec<ast::Case> = Vec::new();
        for case in cases {
            let last = case.values.len().saturating_sub(1);
            for (index, value) in case.values.iter().enumerate() {
                let body = if index == last {
                    self.stmts(&case.body)
                } else {
                    Vec::new()
                };
                flat.push(ast::Case::new(
                    (!matches!(value.kind, ExprKind::Default)).then(|| self.expr(value)),
                    body,
                ));
            }
        }
        Self::labeled(
            label,
            ast::Stmt::new(ast::StmtKind::Switch {
                scrutinee: self.expr(scrutinee),
                cases: flat,
            }),
        )
    }

    /// Try/catch/finally statement (finally gated exactly as
    /// the token printer gates it).
    pub(super) fn try_stmt(
        &self,
        body: &[Stmt],
        catches: &[Catch],
        finally: Option<&[Stmt]>,
    ) -> ast::Stmt {
        let finally_stmts = finally.unwrap_or(&[]);
        let finally_branch = (catches.is_empty() || !finally_stmts.is_empty())
            .then(|| Box::new(self.block(finally_stmts)));
        ast::Stmt::new(ast::StmtKind::Try {
            body: Box::new(self.block(body)),
            catches: catches
                .iter()
                .map(|catch| {
                    ast::Catch::new(
                        ast::Param::new(Symbol::intern(&catch.var)).with_type(
                            (!catch.ty.is_empty()).then(|| super::names::type_ref(&catch.ty)),
                        ),
                        Box::new(self.block(&catch.body)),
                    )
                })
                .collect(),
            finally: finally_branch,
        })
    }

    /// `with (target) { body }` statement.
    pub(super) fn with_stmt(&self, target: &ExprRef, body: &[Stmt]) -> ast::Stmt {
        ast::Stmt::new(ast::StmtKind::With {
            target: self.expr(target),
            body: Box::new(self.block(body)),
        })
    }
}

/// One expression, a comma `Paren` for several, raw empty for
/// none.
fn expr_or_paren(items: Vec<ast::Expr>) -> ast::Expr {
    match items.len() {
        0 => ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
        1 => items
            .into_iter()
            .next()
            .unwrap_or_else(|| ast::Expr::spanless(ast::ExprKind::Placeholder(String::new()))),
        _ => ast::Expr::spanless(ast::ExprKind::Paren(items)),
    }
}
