//! Unary operators and `++`/`--` in value mode: folding (`typeof`
//! on literals), conversions and the increment shapes (locals,
//! single-resolution member targets, legacy fallback).

/// Which value an increment leaves on the stack.
#[derive(Clone, Copy, PartialEq, Eq)]
enum IncrResultKind {
    /// Statement position: nothing.
    Void,
    /// `++x`: the new value.
    Prefix,
    /// `x++`: the old value.
    Postfix,
}

use super::super::Result;
use super::super::frame::Frame;
use crate::op::{
    OP_BITNOT, OP_CONVERT_D, OP_CONVERT_I, OP_DECREMENT, OP_DECREMENT_I, OP_DUP, OP_FINDPROPSTRICT,
    OP_GETPROPERTY, OP_INCREMENT, OP_INCREMENT_I, OP_KILL, OP_NEGATE, OP_NOT, OP_PUSHSTRING,
    OP_SETPROPERTY, OP_TYPEOF,
};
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
                // Unary plus is `ToNumber`: numeric operands push as is
                // (`+w` is `getlocal`, `+3` the literal); other locals
                // and dynamic member reads convert to `Number` first
                // (`+o.p` on an `Object` emits `convert_d`).
                self.gen_value(fr, operand)?;
                if self.unary_plus_converts(fr, operand) {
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

    /// Whether unary `+` converts this operand to `Number`: local
    /// values (typed non-numeric or untyped), `this` members with a
    /// known non-numeric type, and unresolved members on
    /// `Object`-typed locals. Numeric locals/members and all other
    /// shapes (calls, literals, binary results) keep the plain push.
    fn unary_plus_converts(&self, fr: &Frame, operand: &A::Expr) -> bool {
        let numeric = |t: &A::TypeExpression| {
            !t.is_star() && matches!(t.base.as_str(), "int" | "uint" | "Number" | "double")
        };
        match &operand.kind {
            A::ExprKind::Ident(name) => {
                if fr.locals.contains_key(name) {
                    fr.local_types.get(name).is_none_or(|t| !numeric(t))
                } else {
                    self.member_type(name).is_some_and(|t| !numeric(&t))
                }
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(name) = &selector.kind else {
                    return false;
                };
                if matches!(base.kind, A::ExprKind::This) {
                    self.member_type(name).is_some_and(|t| !numeric(&t))
                } else {
                    // Unresolved member on an Object-typed local (the
                    // `+o.p` shape); typed receivers keep the push.
                    matches!(&base.kind, A::ExprKind::Ident(id) if fr.local_types.get(id).is_some_and(|t| t.base == "Object" && t.args.is_empty()))
                }
            }
            _ => false,
        }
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

    /// Whether `name` is an `int` local (register): typed increments use
    /// `increment_i`/`decrement_i`, everything else the generic opcode.
    fn is_int_local(fr: &Frame, name: &str) -> bool {
        fr.locals.contains_key(name)
            && fr
                .local_types
                .get(name)
                .is_some_and(|t| t.base == "int" && t.args.is_empty() && !t.is_star())
    }

    /// Increment opcode for `op` (+`_i` when `is_int`).
    fn incr_op(op: A::UnOp, is_int: bool) -> u8 {
        let inc = matches!(op, A::UnOp::PreInc | A::UnOp::PostInc);
        match (inc, is_int) {
            (true, true) => OP_INCREMENT_I,
            (true, false) => OP_INCREMENT,
            (false, true) => OP_DECREMENT_I,
            (false, false) => OP_DECREMENT,
        }
    }

    /// Prefix `++`/`--` in value mode: locals use the register `dup`
    /// shape; scope/this members and member targets the single-resolution
    /// shape with a trailing `dup` of the new value.
    fn gen_prefix_incr(&mut self, fr: &mut Frame, op: A::UnOp, operand: &A::Expr) -> Result<()> {
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            fr.getlocal(r);
            fr.op0(Self::incr_op(op, Self::is_int_local(fr, name)), 0);
            fr.op0(OP_DUP, 1);
            fr.setlocal(r);
            return Ok(());
        }
        self.gen_resolved_incr(fr, op, operand, IncrResultKind::Prefix)
    }

    /// Postfix `++`/`--` in value mode: the old value stays on the stack.
    /// Non-`int` operands convert to `Number` first (ES3 11.3.2 step 6).
    fn gen_postfix_incr(&mut self, fr: &mut Frame, op: A::UnOp, operand: &A::Expr) -> Result<()> {
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            let is_int = Self::is_int_local(fr, name);
            fr.getlocal(r);
            if !is_int {
                fr.op0(OP_CONVERT_D, 0);
            }
            fr.op0(OP_DUP, 1);
            fr.op0(Self::incr_op(op, is_int), 0);
            fr.setlocal(r);
            return Ok(());
        }
        self.gen_resolved_incr(fr, op, operand, IncrResultKind::Postfix)
    }

    /// Void `++`/`--` (statement position): locals store straight back
    /// (verified `UNARY_IncrementLocalOp_I` shape); scope/this members and
    /// member targets use the single-resolution shape with `kill`s.
    pub(in crate::emitter) fn gen_void_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        operand: &A::Expr,
    ) -> Result<()> {
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            let is_int = Self::is_int_local(fr, name);
            fr.getlocal(r);
            fr.op0(Self::incr_op(op, is_int), 0);
            if is_int {
                fr.op0(OP_CONVERT_I, 0);
            } else {
                self.convert_local(fr, name);
            }
            fr.setlocal(r);
            return Ok(());
        }
        self.gen_resolved_incr(fr, op, operand, IncrResultKind::Void)
    }

    /// Increment over a resolved target (scope/this/member): the object
    /// resolves once, dup'd to a temp; the value temp stores back via
    /// `setproperty`; both temps die with `kill`. Int-typed slots take
    /// `increment_i`/`decrement_i` with no conversion; anything else the
    /// generic opcode (postfix values convert to `Number` first).
    fn gen_resolved_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        target: &A::Expr,
        result: IncrResultKind,
    ) -> Result<()> {
        // Resolve the object and the property multiname. Scope names
        // (`findpropstrict`) and `this` members (`getlocal_0`) intern the
        // multiname first (like the load path); member bases evaluate
        // first so their pool entries precede it.
        enum Obj {
            Scope(u32),
            This(u32),
            Base(u32),
        }
        let obj = match &target.kind {
            A::ExprKind::Ident(name) => {
                if let Some(m) = self.own_member(name) {
                    let mn = self.own_mn(&m);
                    if m.is_static || self.cur_static {
                        Obj::Scope(mn)
                    } else {
                        Obj::This(mn)
                    }
                } else if let Some((dotted, m)) = self.chain_member(name) {
                    let mn = self.inherited_mn(&dotted, &m);
                    Obj::Scope(mn)
                } else {
                    Obj::Scope(self.qname_public(name))
                }
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(name) = &selector.kind else {
                    return self.gen_legacy_incr(fr, op, target, result);
                };
                if matches!(base.kind, A::ExprKind::This) {
                    let mn = match self.own_member(name) {
                        Some(m) => self.own_mn(&m),
                        None => match self.chain_member(name) {
                            Some((dotted, m)) => self.inherited_mn(&dotted, &m),
                            None => self.prop_mn(name, false),
                        },
                    };
                    Obj::This(mn)
                } else if matches!(base.kind, A::ExprKind::Super) {
                    return self.gen_legacy_incr(fr, op, target, result);
                } else {
                    self.gen_value(fr, base)?;
                    // Unresolved members on Object / same-file-typed
                    // locals increment over the scope namespace set.
                    let mn = match self.unresolved_member_mn(fr, base, name) {
                        Some(mn) => mn,
                        None => self.prop_mn(name, false),
                    };
                    Obj::Base(mn)
                }
            }
            _ => return self.gen_legacy_incr(fr, op, target, result),
        };
        let is_int = self.incr_target_is_int(target);
        match obj {
            Obj::Scope(mn) => {
                fr.op1(OP_FINDPROPSTRICT, mn, 1);
            }
            Obj::This(_) => {
                fr.getlocal(0);
            }
            Obj::Base(_) => {}
        }
        let mn = match obj {
            Obj::Scope(mn) | Obj::This(mn) | Obj::Base(mn) => mn,
        };
        fr.op0(OP_DUP, 1);
        let tb = fr.tmp();
        fr.setlocal(tb);
        fr.op1(OP_GETPROPERTY, mn, 0);
        if result == IncrResultKind::Postfix && !is_int {
            fr.op0(OP_CONVERT_D, 0);
        }
        if result == IncrResultKind::Postfix {
            fr.op0(OP_DUP, 1);
        }
        fr.op0(Self::incr_op(op, is_int), 0);
        if result == IncrResultKind::Prefix {
            fr.op0(OP_DUP, 1);
        }
        let tv = fr.tmp();
        fr.setlocal(tv);
        fr.getlocal(tb);
        fr.getlocal(tv);
        fr.op1(OP_SETPROPERTY, mn, -2);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(tv);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(tb);
        // The reference frees both temps (`freeTemp`): a following member
        // increment reuses the same registers (`kill 12; kill 11` then the
        // next shape reuses 11, 12). Push value-temp first so the base pops
        // first, matching the allocation order.
        fr.free_tmp(tv);
        fr.free_tmp(tb);
        Ok(())
    }

    /// Whether an increment target uses the `increment_i`/`decrement_i`
    /// opcode: a `this`-scoped member or ident the class declares `int`.
    fn incr_target_is_int(&self, target: &A::Expr) -> bool {
        match &target.kind {
            A::ExprKind::Ident(name) => self.member_is_int(name),
            A::ExprKind::Member { base, selector } => {
                if !matches!(base.kind, A::ExprKind::This) {
                    return false;
                }
                if let A::SelectorKind::Name(name) = &selector.kind {
                    self.member_is_int(name)
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Fallback increment for exotic targets (qualified/computed/super):
    /// the previous resolve-twice shape with the generic opcode.
    fn gen_legacy_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        target: &A::Expr,
        result: IncrResultKind,
    ) -> Result<()> {
        let inc = matches!(op, A::UnOp::PreInc | A::UnOp::PostInc);
        let code = if inc { OP_INCREMENT } else { OP_DECREMENT };
        match result {
            IncrResultKind::Void => {
                self.gen_target_value(fr, target)?;
                fr.op0(code, 0);
                self.gen_store_top(fr, target)?;
            }
            IncrResultKind::Prefix => {
                self.gen_target_value(fr, target)?;
                fr.op0(code, 0);
                let t = fr.tmp();
                fr.setlocal(t);
                fr.getlocal(t);
                self.gen_store_top(fr, target)?;
                fr.getlocal(t);
            }
            IncrResultKind::Postfix => {
                self.gen_target_value(fr, target)?;
                fr.op0(OP_DUP, 1);
                let old = fr.tmp();
                fr.setlocal(old);
                fr.getlocal(old);
                fr.op0(code, 0);
                let newv = fr.tmp();
                fr.setlocal(newv);
                fr.getlocal(newv);
                self.gen_store_top(fr, target)?;
                fr.getlocal(old);
            }
        }
        Ok(())
    }
}
