//! Unary operators and `++`/`--` in value mode: folding (`typeof`
//! on literals), conversions and the increment shapes (locals,
//! single-resolution member targets, legacy fallback).
use super::super::Result;
use super::super::frame::Frame;
use crate::op::{OP_BITNOT, OP_CONVERT_D, OP_NEGATE, OP_NOT, OP_PUSHSTRING, OP_TYPEOF};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    pub(in crate::emitter) fn gen_unary_value(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        operand: &A::Expr,
    ) -> Result<()> {
        match op {
            A::UnOp::Neg => {
                // Unary minus on a numeric literal folds into the literal
                // (`ConstantEvaluator`): `-5` pushes the wrapped byte,
                // `-0.0` interns the negative zero (never `negate`).
                if let A::ExprKind::Number(raw) = &operand.kind
                    && self.gen_negated_number(fr, raw)
                {
                    return Ok(());
                }
                self.gen_value(fr, operand)?;
                fr.op0(OP_NEGATE, 0);
            }
            A::UnOp::Plus => {
                // Unary plus resolves the `UnaryPlusOp` overloads: an
                // `int`-typed operand (or a numeric literal, which folds)
                // emits nothing (`+w` is `getlocal`, `+3` the literal);
                // anything else converts through `Number` first
                // (`Convert_d`, verified against the reference for `*`,
                // `Number` and `uint` locals and member reads).
                self.gen_value(fr, operand)?;
                if !self.unary_plus_is_int(fr, operand) {
                    fr.op0(OP_CONVERT_D, 0);
                }
            }
            A::UnOp::Not => {
                self.gen_value(fr, operand)?;
                fr.op0(OP_NOT, 0);
            }
            A::UnOp::BitNot => {
                self.gen_value(fr, operand)?;
                fr.op0(OP_BITNOT, 0);
            }
            A::UnOp::Typeof => {
                // `typeof` on a side-effect-free literal folds to its
                // type-name string (`ConstantEvaluator`): `typeof 1` →
                // `pushstring "number"`, nested `typeof typeof 1` →
                // `"string"`. Members and calls still evaluate at runtime
                // (a getter runs).
                if let Some(name) = Self::typeof_literal_name(operand) {
                    let i = self.pool.string(name);
                    fr.op1(OP_PUSHSTRING, i, 1);
                    return Ok(());
                }
                self.gen_value(fr, operand)?;
                fr.op0(OP_TYPEOF, 0);
            }
            A::UnOp::PreInc | A::UnOp::PreDec => {
                self.gen_prefix_incr(fr, op, operand)?;
            }
            A::UnOp::PostInc | A::UnOp::PostDec => {
                self.gen_postfix_incr(fr, op, operand)?;
            }
        }
        Ok(())
    }

    /// Type name that `typeof` folds to for a side-effect-free operand:
    /// numbers → `"number"`, strings → `"string"`, booleans →
    /// `"boolean"`, `null` → `"object"`, and a `typeof` chain whose core
    /// folds → `"string"`. Anything else (`None`) evaluates at runtime.
    fn typeof_literal_name(e: &A::Expr) -> Option<&'static str> {
        match &e.kind {
            A::ExprKind::Number(_) => Some("number"),
            A::ExprKind::Str(_) => Some("string"),
            A::ExprKind::Bool(_) => Some("boolean"),
            A::ExprKind::Null => Some("object"),
            A::ExprKind::Unary {
                op: A::UnOp::Typeof,
                operand,
            } if Self::typeof_literal_name(operand).is_some() => Some("string"),
            _ => None,
        }
    }

    /// Whether a unary-plus operand resolves to the `int` overload (no
    /// conversion): numeric literals (constant-folded), `int` locals /
    /// slots / params, `int` members (`this.f`, bare `f`, or a same-file
    /// typed receiver field), and parenthesized/negated forms of those.
    /// Binary results are `Number` in the reference, so they convert.
    fn unary_plus_is_int(&self, fr: &Frame, operand: &A::Expr) -> bool {
        match &operand.kind {
            A::ExprKind::Number(_) => true,
            A::ExprKind::Paren(items) if items.len() == 1 => self.unary_plus_is_int(fr, &items[0]),
            A::ExprKind::Unary {
                op: A::UnOp::Neg,
                operand: inner,
            } => self.unary_plus_is_int(fr, inner),
            A::ExprKind::Ident(name) => {
                Self::is_int_local(fr, name)
                    || Self::act_slot_is_int(fr, name)
                    || self.member_is_int(name)
                    || matches!(self.captured_var(name), Some((Some(t), _)) if t.base == "int" && t.args.is_empty() && !t.is_star())
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(field) = &selector.kind else {
                    return false;
                };
                if matches!(base.kind, A::ExprKind::This | A::ExprKind::Super) {
                    return self.member_is_int(field);
                }
                // Same-file typed receiver (`var d:D`, `d.n` with `D.n:int`).
                if let A::ExprKind::Ident(recv) = &base.kind
                    && let Some(ty) = fr.local_types.get(recv)
                {
                    return self.same_file_member_is_int(&ty.base.clone(), field);
                }
                false
            }
            A::ExprKind::Conditional { .. } => {
                Self::branch_type_name(fr, operand).as_deref() == Some("int")
            }
            _ => false,
        }
    }

    /// Whether a same-file class (or its same-file bases) declares `field`
    /// as an `int` slot/const.
    fn same_file_member_is_int(&self, ty_base: &str, field: &str) -> bool {
        let (pkg, short) = self.resolve_type_name(ty_base);
        let mut cur = if pkg.is_empty() {
            short.clone()
        } else {
            format!("{pkg}.{short}")
        };
        loop {
            let Some(members) = self.same_file_members.get(&cur) else {
                return false;
            };
            if let Some(m) = members.iter().find(|m| m.name == field) {
                return m
                    .ty
                    .as_ref()
                    .is_some_and(|t| t.base == "int" && t.args.is_empty() && !t.is_star());
            }
            match self.same_file_bases.get(&cur) {
                Some(Some(base)) => cur = base.clone(),
                _ => return false,
            }
        }
    }
}
