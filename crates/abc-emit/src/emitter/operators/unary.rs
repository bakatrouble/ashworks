//! Unary operators and `++`/`--` in value mode: folding (`typeof`
//! on literals), conversions and the increment shapes (locals,
//! single-resolution member targets, legacy fallback).
use super::super::frame::Frame;
use super::super::{Result, TRAIT_GETTER, TRAIT_SETTER};
use ash_abc_core::op::{OP_BITNOT, OP_CONVERT_D, OP_NEGATE, OP_NOT, OP_PUSHSTRING, OP_TYPEOF};
use ash_asc_parser::ast as A;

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
                // `typeof` folds to its type-name string when the
                // operand's static type is a value type with a fixed
                // `typeof` result (`ConstantEvaluator`): literals, and
                // `String`/`int`/`Number`/`Boolean`-typed locals (the
                // operand is then not evaluated at all). `uint`, class
                // types, `*` and `null` keep the runtime `typeof`.
                if let Some(name) = self.typeof_fold_name(fr, operand) {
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

    /// Type name that `typeof` folds to for an operand whose static
    /// type fixes the result: number/string/boolean literals,
    /// `String`/`int`/`Number`/`Boolean`-typed locals, and a `typeof`
    /// chain whose core folds (`"string"`). Anything else (`None`)
    /// evaluates at runtime.
    fn typeof_fold_name(&self, fr: &Frame, e: &A::Expr) -> Option<&'static str> {
        match &e.kind {
            A::ExprKind::Number(_) => Some("number"),
            A::ExprKind::Str(_) => Some("string"),
            A::ExprKind::Bool(_) => Some("boolean"),
            A::ExprKind::Paren(items) if items.len() == 1 => self.typeof_fold_name(fr, &items[0]),
            A::ExprKind::Unary {
                op: A::UnOp::Typeof,
                operand,
            } if self.typeof_fold_name(fr, operand).is_some() => Some("string"),
            A::ExprKind::Unary {
                op: A::UnOp::Neg,
                operand,
            } if matches!(operand.kind, A::ExprKind::Number(_)) => Some("number"),
            A::ExprKind::Ident(name) => {
                // Ident facts first for local/captured sites (S3):
                // the fact resolution is this chain (minus member,
                // which this fold never consulted).
                let ty = match self.fact_for(e.id) {
                    Some(fact)
                        if matches!(
                            fact.site,
                            ash_asc_semantics::typed::IdentSite::Local
                                | ash_asc_semantics::typed::IdentSite::Param
                                | ash_asc_semantics::typed::IdentSite::Activation
                                | ash_asc_semantics::typed::IdentSite::Catch
                                | ash_asc_semantics::typed::IdentSite::Captured
                        ) =>
                    {
                        fact.declared.clone()
                    }
                    // Catch derivation: inside a handler
                    // only the seeded/removed `local_types` entry
                    // counts; slot/captured fallbacks would read the
                    // shadowed binding.
                    _ if fr.is_catch_param(name) => fr.local_types.get(name).cloned(),
                    _ => fr
                        .local_types
                        .get(name)
                        .cloned()
                        .or_else(|| {
                            fr.act_slot_list
                                .iter()
                                .find(|s| &s.name == name)
                                .and_then(|s| s.ty.clone())
                        })
                        .or_else(|| match self.captured_var(name) {
                            Some((Some(t), _)) => Some(t),
                            _ => None,
                        }),
                }?;
                if !ty.args().is_empty() || ty.is_star() {
                    return None;
                }
                match ty.head().as_str() {
                    "String" => Some("string"),
                    "int" | "Number" => Some("number"),
                    "Boolean" => Some("boolean"),
                    _ => None,
                }
            }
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
                self.is_int_local(fr, operand)
                    || Self::act_slot_is_int(fr, name)
                    || self.member_is_int(name, operand.span)
                    || matches!(self.captured_var(name), Some((Some(t), _)) if t.is_name("int") && !t.is_star())
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(field) = &selector.kind else {
                    return false;
                };
                if matches!(base.kind, A::ExprKind::This | A::ExprKind::Super) {
                    return self.member_is_int(field, operand.span);
                }
                // Same-file typed receiver (`var d:D`, `d.n` with `D.n:int`).
                // Ident facts first for local-site bases (S3).
                if let A::ExprKind::Ident(recv) = &base.kind {
                    if let Some(Some(ty)) = self.fact_local_type(base) {
                        return self.same_file_member_is_int(&ty.head(), field);
                    }
                    if let Some(ty) = fr.local_types.get(recv) {
                        return self.same_file_member_is_int(&ty.head(), field);
                    }
                }
                false
            }
            A::ExprKind::Conditional { .. } => {
                self.branch_type_name(fr, operand).as_deref() == Some("int")
            }
            _ => false,
        }
    }

    /// Whether a same-file class (or its same-file bases) declares
    /// `field` with `int` value type: an `int` slot/const, or an
    /// `int`-returning getter (the `[Bindable]` accessor-pair shape).
    pub(super) fn same_file_member_is_int(&self, ty_base: &str, field: &str) -> bool {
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
            if let Some(m) = members
                .iter()
                .find(|m| m.name == field && m.kind != TRAIT_SETTER)
            {
                let ty = if m.kind == TRAIT_GETTER {
                    m.ret.as_ref()
                } else {
                    m.ty.as_ref()
                };
                return ty.is_some_and(|t| t.is_name("int") && !t.is_star());
            }
            match self.same_file_bases.get(&cur) {
                Some(Some(base)) => cur = base.clone(),
                _ => return false,
            }
        }
    }
}
