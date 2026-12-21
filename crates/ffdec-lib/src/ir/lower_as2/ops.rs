// SPDX-License-Identifier: LGPL-3.0-or-later
//! Operation lowering: binary/unary/assign/conditional forms,
//! replicating the token printer's wrapping and coercion
//! decisions over the IR.

use ash_ast::as2::ast::{self as ast, Affix, BinaryOperator, UnaryOperator};
use ash_ast::as2::span::Span;

use super::Lower;
use super::names;
use crate::ir::shape::{self, Prec, WrapSide};
use crate::ir::tokens::{display_convert, needs_coerce};
use crate::ir::{BinOp, ExprKind, ExprRef, TypeExpr, UnOp};

/// Symbolic AS2 binary operator for an IR operator (the
/// `as`/`is`/`in`/`??` flavours have no AS2 AST form).
fn binop(op: BinOp) -> Option<BinaryOperator> {
    Some(match op {
        BinOp::Add => BinaryOperator::Add,
        BinOp::StringAdd => BinaryOperator::StringAdd,
        BinOp::Sub => BinaryOperator::Sub,
        BinOp::Mul => BinaryOperator::Multiply,
        BinOp::Div => BinaryOperator::Divide,
        BinOp::Mod => BinaryOperator::Modulo,
        BinOp::LShift => BinaryOperator::BitShiftLeft,
        BinOp::RShift => BinaryOperator::BitShiftRight,
        BinOp::URShift => BinaryOperator::BitShiftRightUnsigned,
        BinOp::BitAnd => BinaryOperator::BitAnd,
        BinOp::BitOr => BinaryOperator::BitOr,
        BinOp::BitXor => BinaryOperator::BitXor,
        BinOp::Eq => BinaryOperator::Equal,
        BinOp::StrictEq => BinaryOperator::StrictEqual,
        BinOp::Neq => BinaryOperator::NotEqual,
        BinOp::StrictNeq => BinaryOperator::StrictNotEqual,
        BinOp::Lt => BinaryOperator::LessThan,
        BinOp::Le => BinaryOperator::LessThanEqual,
        BinOp::Gt => BinaryOperator::GreaterThan,
        BinOp::Ge => BinaryOperator::GreaterThanEqual,
        BinOp::And => BinaryOperator::LogicalAnd,
        BinOp::Or => BinaryOperator::LogicalOr,
        BinOp::As2And => BinaryOperator::BooleanAnd,
        BinOp::As2Or => BinaryOperator::BooleanOr,
        BinOp::InstanceOf => BinaryOperator::InstanceOf,
        BinOp::In | BinOp::As | BinOp::Is | BinOp::NullCoalesce => return None,
    })
}

impl Lower<'_> {
    /// The `appendTry` funnel: implicit coerce insertion,
    /// Boolean double-negation elision, optional paren strip.
    pub(super) fn try_expr(
        &self,
        expr: &ExprRef,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ast::Expr {
        if implicit_coerce == "Boolean"
            && let ExprKind::Unary {
                op: UnOp::Not,
                operand: inner,
                ..
            } = &expr.kind
            && let ExprKind::Unary {
                op: UnOp::Not,
                operand: innermost,
                ..
            } = &inner.kind
        {
            return self.bool_expr(innermost);
        }
        if no_parenthesis {
            match &expr.kind {
                ExprKind::Paren(inner) => return self.try_expr(inner, "", false),
                ExprKind::Comma(items) => return self.comma(items),
                _ => {}
            }
        }
        if needs_coerce(self.ctx(), expr, implicit_coerce)
            && display_convert(implicit_coerce, expr, false, false)
        {
            return ast::Expr::call(ast::Expr::ident(implicit_coerce), vec![self.expr(expr)]);
        }
        self.expr(expr)
    }

    /// Boolean-context lowering of an expression.
    pub(super) fn bool_expr(&self, expr: &ExprRef) -> ast::Expr {
        self.try_expr(expr, "Boolean", false)
    }

    /// Comma expression in parenthesized raw-text form (the
    /// AS2 AST has no comma-expression node; the parenthesis
    /// group is the token printer's wrap).
    pub(super) fn comma(&self, items: &[ExprRef]) -> ast::Expr {
        if items.is_empty() {
            return ast::Expr::raw_text(String::new());
        }
        let joined = items
            .iter()
            .map(|item| super::expr_source(self.ctx(), item))
            .collect::<Vec<_>>()
            .join(", ");
        Self::paren(ast::Expr::raw_text(joined))
    }

    /// Binary operation.
    pub(super) fn binary(
        &self,
        expr: &ExprRef,
        op: BinOp,
        left: &ExprRef,
        right: &ExprRef,
    ) -> ast::Expr {
        let prec = shape::binop_prec(op);
        match binop(op) {
            Some(op) => ast::Expr::binary(
                op,
                self.wrapped(left, prec, WrapSide::Left),
                self.wrapped(right, prec, WrapSide::Right),
            ),
            None => self.raw_expr(expr),
        }
    }

    /// Unary operation.
    pub(super) fn unary(&self, op: UnOp, operand: &ExprRef) -> ast::Expr {
        /// Operand wrapped when the token printer groups it.
        fn operand_of(lower: &Lower<'_>, operand: &ExprRef) -> ast::Expr {
            if Lower::wrap_needed(operand, Prec::Unary, WrapSide::Operand) {
                Lower::paren(lower.expr(operand))
            } else {
                lower.expr(operand)
            }
        }
        match op {
            UnOp::PostInc => ast::Expr::new(
                Span::default(),
                ast::ExprKind::UnaryOperator(
                    UnaryOperator::Increment(Affix::Postfix),
                    Box::new(self.expr(operand)),
                ),
            ),
            UnOp::PostDec => ast::Expr::new(
                Span::default(),
                ast::ExprKind::UnaryOperator(
                    UnaryOperator::Decrement(Affix::Postfix),
                    Box::new(self.expr(operand)),
                ),
            ),
            UnOp::TypeOf => ast::Expr::new(
                Span::default(),
                ast::ExprKind::TypeOf(Box::new(operand_of(self, operand))),
            ),
            UnOp::Neg => ast::Expr::new(
                Span::default(),
                ast::ExprKind::UnaryOperator(
                    UnaryOperator::Sub,
                    Box::new(operand_of(self, operand)),
                ),
            ),
            UnOp::Plus | UnOp::Not | UnOp::BitNot | UnOp::PreInc | UnOp::PreDec => {
                let asc_op = match op {
                    UnOp::Not => UnaryOperator::LogicalNot,
                    UnOp::BitNot => UnaryOperator::BitNot,
                    UnOp::PreInc => UnaryOperator::Increment(Affix::Prefix),
                    UnOp::PreDec => UnaryOperator::Decrement(Affix::Prefix),
                    UnOp::Plus | UnOp::PostInc | UnOp::PostDec | UnOp::Neg | UnOp::TypeOf => {
                        UnaryOperator::Add
                    }
                };
                ast::Expr::new(
                    Span::default(),
                    ast::ExprKind::UnaryOperator(asc_op, Box::new(operand_of(self, operand))),
                )
            }
        }
    }

    /// Ternary conditional (Boolean condition, operand wraps).
    pub(super) fn conditional(
        &self,
        cond: &ExprRef,
        then_: &ExprRef,
        else_: &ExprRef,
    ) -> ast::Expr {
        fn conditional_wrap(expr: &ExprRef) -> bool {
            let prec = shape::precedence(expr);
            prec >= Prec::Conditional
                && prec != Prec::None
                && !matches!(expr.kind, ExprKind::Comma(_))
        }
        let cond_lowered = self.try_expr(cond, "Boolean", true);
        ast::Expr::new(
            Span::default(),
            ast::ExprKind::Ternary {
                condition: Box::new(if conditional_wrap(cond) {
                    Self::paren(cond_lowered)
                } else {
                    cond_lowered
                }),
                yes: Box::new(if conditional_wrap(then_) {
                    Self::paren(self.expr(then_))
                } else {
                    self.expr(then_)
                }),
                no: Box::new(if conditional_wrap(else_) {
                    Self::paren(self.expr(else_))
                } else {
                    self.expr(else_)
                }),
            },
        )
    }

    /// `Type(value)` conversion when displayed, else the value.
    pub(super) fn coerced(
        &self,
        value: &ExprRef,
        ty: &TypeExpr,
        is_coerce: bool,
        downcast: bool,
    ) -> ast::Expr {
        if display_convert(ty.as_str(), value, is_coerce, downcast) {
            let callee =
                names::name_expr(ty.as_str()).unwrap_or_else(|| ast::Expr::ident(ty.as_str()));
            ast::Expr::call(callee, vec![self.expr(value)])
        } else {
            self.expr(value)
        }
    }

    /// `value ± 1` increment amount (with `int()` wraps).
    pub(super) fn inc_amt(
        &self,
        value: &ExprRef,
        increment: bool,
        integer: bool,
        value_is_int: bool,
    ) -> ast::Expr {
        let op = if increment {
            BinaryOperator::Add
        } else {
            BinaryOperator::Sub
        };
        let one = || ast::Expr::integer(1);
        let int_call = |inner: ast::Expr| ast::Expr::call(ast::Expr::ident("int"), vec![inner]);
        let sum = if integer && !value_is_int {
            ast::Expr::binary(op, int_call(self.expr(value)), one())
        } else {
            ast::Expr::binary(
                op,
                self.wrapped(value, Prec::Additive, WrapSide::Operand),
                one(),
            )
        };
        if integer { int_call(sum) } else { sum }
    }
}
