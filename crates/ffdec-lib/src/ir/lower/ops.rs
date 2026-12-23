// SPDX-License-Identifier: LGPL-3.0-or-later
//! Operation lowering: binary/unary/assign/conditional forms,
//! replicating the token printer's wrapping and coercion
//! decisions over the IR.

use ash_ast::as3::ast::{self as ast};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::ir::shape::{self, Prec, WrapSide};
use crate::ir::tokens::{display_convert, needs_coerce};
use crate::ir::{BinOp, ExprKind, ExprRef, TypeExpr, UnOp};

/// Symbolic asc binary operator for an IR operator (the
/// keyword/null-coalesce flavours have no asc form).
fn binop(op: BinOp) -> Option<ast::BinOp> {
    Some(match op {
        BinOp::Add => ast::BinOp::Add,
        BinOp::Sub => ast::BinOp::Sub,
        BinOp::Mul => ast::BinOp::Mul,
        BinOp::Div => ast::BinOp::Div,
        BinOp::Mod => ast::BinOp::Mod,
        BinOp::LShift => ast::BinOp::Shl,
        BinOp::RShift => ast::BinOp::Shr,
        BinOp::URShift => ast::BinOp::ShrU,
        BinOp::BitAnd => ast::BinOp::BitAnd,
        BinOp::BitOr => ast::BinOp::BitOr,
        BinOp::BitXor => ast::BinOp::BitXor,
        BinOp::Eq => ast::BinOp::EqEq,
        BinOp::StrictEq => ast::BinOp::EqEqEq,
        BinOp::Neq => ast::BinOp::BangEq,
        BinOp::StrictNeq => ast::BinOp::BangEqEq,
        BinOp::Lt => ast::BinOp::Lt,
        BinOp::Le => ast::BinOp::LtEq,
        BinOp::Gt => ast::BinOp::Gt,
        BinOp::Ge => ast::BinOp::GtEq,
        BinOp::And => ast::BinOp::And,
        BinOp::Or => ast::BinOp::Or,
        BinOp::In => ast::BinOp::In,
        BinOp::NullCoalesce => ast::BinOp::NullCoalesce,
        BinOp::StringAdd
        | BinOp::As2And
        | BinOp::As2Or
        | BinOp::As
        | BinOp::Is
        | BinOp::InstanceOf => return None,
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
            return ast::Expr::spanless(ast::ExprKind::Call {
                callee: Box::new(ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(
                    implicit_coerce,
                )))),
                args: vec![self.expr(expr)],
            });
        }
        self.expr(expr)
    }

    /// Boolean-context lowering of an expression.
    pub(super) fn bool_expr(&self, expr: &ExprRef) -> ast::Expr {
        self.try_expr(expr, "Boolean", false)
    }

    /// Binary operation (type tests become `as`/`is`/
    /// `instanceof` kinds with a type-reference operand).
    pub(super) fn binary(
        &self,
        expr: &ExprRef,
        op: BinOp,
        left: &ExprRef,
        right: &ExprRef,
    ) -> ast::Expr {
        let prec = shape::binop_prec(op);
        let typed = match op {
            BinOp::As => Some(ast::ExprKind::As {
                value: Box::new(self.wrapped(left, prec, WrapSide::Left)),
                ty: self.expr_type_ref(right),
            }),
            BinOp::Is => Some(ast::ExprKind::Is {
                value: Box::new(self.wrapped(left, prec, WrapSide::Left)),
                ty: self.expr_type_ref(right),
            }),
            BinOp::InstanceOf => Some(ast::ExprKind::InstanceOf {
                value: Box::new(self.wrapped(left, prec, WrapSide::Left)),
                ty: self.expr_type_ref(right),
            }),
            _ => None,
        };
        if let Some(kind) = typed {
            return ast::Expr::spanless(kind);
        }
        match binop(op) {
            Some(op) => ast::Expr::spanless(ast::ExprKind::Binary {
                op,
                left: Box::new(self.wrapped(left, prec, WrapSide::Left)),
                right: Box::new(self.wrapped(right, prec, WrapSide::Right)),
            }),
            None => self.raw_expr(expr),
        }
    }

    /// Unary operation.
    pub(super) fn unary(&self, op: UnOp, operand: &ExprRef) -> ast::Expr {
        let asc_op = match op {
            UnOp::PostInc => {
                return ast::Expr::spanless(ast::ExprKind::Unary {
                    op: ast::UnOp::PostInc,
                    operand: Box::new(self.expr(operand)),
                });
            }
            UnOp::PostDec => {
                return ast::Expr::spanless(ast::ExprKind::Unary {
                    op: ast::UnOp::PostDec,
                    operand: Box::new(self.expr(operand)),
                });
            }
            UnOp::Neg => ast::UnOp::Neg,
            UnOp::Plus => ast::UnOp::Plus,
            UnOp::Not => ast::UnOp::Not,
            UnOp::BitNot => ast::UnOp::BitNot,
            UnOp::TypeOf => ast::UnOp::Typeof,
            UnOp::PreInc => ast::UnOp::PreInc,
            UnOp::PreDec => ast::UnOp::PreDec,
        };
        let operand = if Self::wrap_needed(operand, Prec::Unary, WrapSide::Operand) {
            Self::paren(self.expr(operand))
        } else {
            self.expr(operand)
        };
        ast::Expr::spanless(ast::ExprKind::Unary {
            op: asc_op,
            operand: Box::new(operand),
        })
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
        ast::Expr::spanless(ast::ExprKind::Conditional {
            cond: Box::new(if conditional_wrap(cond) {
                Self::paren(cond_lowered)
            } else {
                cond_lowered
            }),
            then_branch: Box::new(if conditional_wrap(then_) {
                Self::paren(self.expr(then_))
            } else {
                self.expr(then_)
            }),
            else_branch: Box::new(if conditional_wrap(else_) {
                Self::paren(self.expr(else_))
            } else {
                self.expr(else_)
            }),
        })
    }

    /// Comma expression in parenthesized form.
    pub(super) fn comma(&self, items: &[ExprRef]) -> ast::Expr {
        if items.is_empty() {
            return ast::Expr::spanless(ast::ExprKind::Placeholder(String::new()));
        }
        ast::Expr::spanless(ast::ExprKind::Paren(
            items.iter().map(|item| self.expr(item)).collect(),
        ))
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
            let callee = names::name_expr(ty.as_str()).unwrap_or_else(|| {
                ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(ty.as_str())))
            });
            ast::Expr::spanless(ast::ExprKind::Call {
                callee: Box::new(callee),
                args: vec![self.expr(value)],
            })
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
            ast::BinOp::Add
        } else {
            ast::BinOp::Sub
        };
        let one = || ast::Expr::spanless(ast::ExprKind::Number("1".to_string()));
        let int_call = |inner: ast::Expr| {
            ast::Expr::spanless(ast::ExprKind::Call {
                callee: Box::new(ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(
                    "int",
                )))),
                args: vec![inner],
            })
        };
        let sum = if integer && !value_is_int {
            ast::Expr::spanless(ast::ExprKind::Binary {
                op,
                left: Box::new(int_call(self.expr(value))),
                right: Box::new(one()),
            })
        } else {
            ast::Expr::spanless(ast::ExprKind::Binary {
                op,
                left: Box::new(self.wrapped(value, Prec::Additive, WrapSide::Operand)),
                right: Box::new(one()),
            })
        };
        if integer { int_call(sum) } else { sum }
    }
}
