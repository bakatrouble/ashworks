// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flow-control lowering: if/loops/switch/try/with, mirroring
//! the token printer's condition lists, Boolean coercion of
//! trailing conditions, and clause assembly.

use ash_ast::as2::ast::{self as ast, Catch, ForCondition, SwitchElement, TryCatch};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::stmt::loop_name;
use crate::graph::ir::shape::{self, WrapSide};
use crate::graph::ir::{BinOp, Catch as IrCatch, ExprKind, ExprRef, Stmt, SwitchCase};

impl Lower<'_> {
    /// `label: stmt` when the loop carries a label.
    pub(super) fn labeled(label: Option<i64>, stmt: ast::Statement) -> ast::Statement {
        match label {
            Some(id) => Spanned::labeled(loop_name(id), stmt),
            None => stmt,
        }
    }

    /// Braced block statement around a lowered list.
    fn block(&self, stmts: &[Stmt]) -> ast::Statement {
        Spanned::block(self.stmts(stmts))
    }

    /// Comma-joined condition list as one expression: the
    /// last item lowered as a Boolean; several items join as
    /// bare raw text (the AS2 AST has no comma-expression
    /// node, and control-flow headers already parenthesize).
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
        joined_exprs(items)
    }

    /// For-header expression list lowered in order (empty
    /// items filtered, as the token printer lists them).
    fn expr_list(&self, items: &[ExprRef]) -> Vec<ast::Expr> {
        items
            .iter()
            .filter(|item| !matches!(item.kind, ExprKind::Empty))
            .map(|item| self.expr(item))
            .collect()
    }

    /// `if (cond) { then } [else …]` with else-if chains kept
    /// unbraced, as the token printer prints them.
    pub(super) fn if_stmt(&self, cond: &ExprRef, then_: &[Stmt], els: &[Stmt]) -> ast::Statement {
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
        Spanned::new(
            Span::default(),
            ast::StatementKind::If {
                condition: self.bool_expr(cond),
                yes: Box::new(self.block(then_)),
                no: else_branch,
            },
        )
    }

    /// While/universal loop statement.
    pub(super) fn while_stmt(
        &self,
        cond: &[ExprRef],
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Statement {
        Self::labeled(
            label,
            Spanned::new(
                Span::default(),
                ast::StatementKind::While {
                    condition: self.cond_list(cond),
                    body: Box::new(self.block(body)),
                },
            ),
        )
    }

    /// Do-while loop statement.
    pub(super) fn do_while_stmt(
        &self,
        body: &[Stmt],
        cond: &[ExprRef],
        label: Option<i64>,
    ) -> ast::Statement {
        Self::labeled(
            label,
            Spanned::new(
                Span::default(),
                ast::StatementKind::DoWhile {
                    condition: self.cond_list(cond),
                    body: Box::new(self.block(body)),
                },
            ),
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
    ) -> ast::Statement {
        let init_items: Vec<&ExprRef> = init
            .iter()
            .filter(|item| !matches!(item.kind, ExprKind::Empty))
            .collect();
        let initialize = match init_items.len() {
            0 => None,
            1 => {
                let single = Stmt::Expr(init_items[0].clone());
                Some(Box::new(self.stmt(&single)))
            }
            _ => {
                let joined = init_items
                    .iter()
                    .map(|item| super::expr_source(self.ctx(), item))
                    .collect::<Vec<_>>()
                    .join(", ");
                Some(Box::new(ast::Statement::placeholder(joined)))
            }
        };
        Self::labeled(
            label,
            Spanned::new(
                Span::default(),
                ast::StatementKind::ForIn {
                    condition: ForCondition::Classic {
                        initialize,
                        condition: vec![self.bool_expr(cond)],
                        update: self.expr_list(step),
                    },
                    body: Box::new(self.block(body)),
                },
            ),
        )
    }

    /// `for (binding in collection)` from the `in` binary
    /// expression (raw fallback for non-`in`/`each` forms).
    pub(super) fn for_in_stmt(
        &self,
        whole: &Stmt,
        each: bool,
        expr: &ExprRef,
        body: &[Stmt],
        label: Option<i64>,
    ) -> ast::Statement {
        if each {
            let _ = whole;
            return Self::labeled(
                label,
                ast::Statement::placeholder(format!(
                    "for each ({}) {}",
                    self.src(expr),
                    self.braced_block_string(body)
                )),
            );
        }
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
                ast::Statement::placeholder(format!(
                    "for ({}) {}",
                    self.src(expr),
                    self.braced_block_string(body)
                )),
            );
        };
        let variable = super::expr_source(self.ctx(), left);
        if variable.is_empty() || variable.contains([' ', '=', '(']) {
            return Self::labeled(
                label,
                ast::Statement::placeholder(format!(
                    "for ({variable} in {}) {}",
                    self.src(right),
                    self.braced_block_string(body)
                )),
            );
        }
        let prec = shape::binop_prec(BinOp::In);
        Self::labeled(
            label,
            Spanned::new(
                Span::default(),
                ast::StatementKind::ForIn {
                    condition: ForCondition::Enumerate {
                        variable,
                        declare: false,
                        object: self.wrapped(right, prec, WrapSide::Right),
                    },
                    body: Box::new(self.block(body)),
                },
            ),
        )
    }

    /// Switch statement: multi-value cases expand to one case
    /// per value, the body carried by the last.
    pub(super) fn switch_stmt(
        &self,
        scrutinee: &ExprRef,
        cases: &[SwitchCase],
        label: Option<i64>,
    ) -> ast::Statement {
        let mut elements: Vec<SwitchElement> = Vec::new();
        for case in cases {
            let last = case.values.len().saturating_sub(1);
            for (index, value) in case.values.iter().enumerate() {
                if matches!(value.kind, ExprKind::Default) {
                    elements.push(SwitchElement::Default);
                } else {
                    elements.push(SwitchElement::Case(Box::new(self.expr(value))));
                }
                if index == last {
                    for stmt in self.stmts(&case.body) {
                        elements.push(SwitchElement::Statement(Box::new(stmt)));
                    }
                }
            }
        }
        Self::labeled(
            label,
            Spanned::new(
                Span::default(),
                ast::StatementKind::Switch {
                    target: self.expr(scrutinee),
                    elements,
                },
            ),
        )
    }

    /// Try/catch/finally statement (finally gated exactly as
    /// the token printer gates it; catch types go to the
    /// typed list, untyped catches to the catch-all slot).
    pub(super) fn try_stmt(
        &self,
        whole: &Stmt,
        body: &[Stmt],
        catches: &[IrCatch],
        finally: Option<&[Stmt]>,
    ) -> ast::Statement {
        let finally_stmts = finally.unwrap_or(&[]);
        let finally_vec = if catches.is_empty() || !finally_stmts.is_empty() {
            self.stmts(finally_stmts)
        } else {
            Vec::new()
        };
        let mut typed: Vec<(Spanned<String>, Catch)> = Vec::new();
        let mut catch_all: Option<Catch> = None;
        for catch in catches {
            let lowered = Catch {
                name: Spanned::new(Span::default(), catch.var.clone()),
                body: self.stmts(&catch.body),
            };
            if catch.ty.is_empty() {
                if catch_all.is_some() {
                    // The AST has one catch-all slot; the
                    // token printer prints every clause.
                    use std::fmt::Write as _;
                    let _ = whole;
                    let mut text = format!("try {}", self.braced_block_string(body));
                    for catch in catches {
                        let ty = if catch.ty.is_empty() {
                            String::new()
                        } else {
                            format!(":{}", catch.ty)
                        };
                        let _ = write!(
                            text,
                            " catch ({}{ty}) {}",
                            catch.var,
                            self.braced_block_string(&catch.body)
                        );
                    }
                    if catches.is_empty() || !finally_stmts.is_empty() {
                        let _ =
                            write!(text, " finally {}", self.braced_block_string(finally_stmts));
                    }
                    return ast::Statement::placeholder(text);
                }
                catch_all = Some(lowered);
            } else {
                typed.push((Spanned::new(Span::default(), catch.ty.clone()), lowered));
            }
        }
        Spanned::new(
            Span::default(),
            ast::StatementKind::Try(TryCatch {
                try_body: self.stmts(body),
                typed_catches: typed,
                catch_all,
                finally: finally_vec,
            }),
        )
    }

    /// `with (target) { body }` statement.
    pub(super) fn with_stmt(&self, target: &ExprRef, body: &[Stmt]) -> ast::Statement {
        Spanned::new(
            Span::default(),
            ast::StatementKind::With {
                target: self.expr(target),
                body: Box::new(self.block(body)),
            },
        )
    }
}

/// One expression, bare comma-joined raw text for several,
/// raw empty for none.
fn joined_exprs(items: Vec<ast::Expr>) -> ast::Expr {
    match items.len() {
        0 => ast::Expr::placeholder(String::new()),
        1 => items
            .into_iter()
            .next()
            .unwrap_or_else(|| ast::Expr::placeholder(String::new())),
        _ => {
            let joined = items
                .iter()
                .map(ast_expr_source)
                .collect::<Vec<_>>()
                .join(", ");
            ast::Expr::placeholder(joined)
        }
    }
}

/// Printed source of one lowered AS2 expression (no trailing
/// `;`), via a synthetic single-statement document.
pub(super) fn ast_expr_source(expr: &ast::Expr) -> String {
    let doc = ast::Document {
        statements: vec![Spanned::expr_stmt(expr.clone())],
    };
    let text = ash_print::as2::print_document(&doc, &ash_print::as2::PrintOptions::default());
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.strip_suffix(';').unwrap_or(text).to_string()
}
