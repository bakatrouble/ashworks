//! Increment/decrement shapes: locals, activation slots, resolved
//! member targets and the legacy fallback.

/// Which value an increment leaves on the stack.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IncrResultKind {
    /// Statement position: nothing.
    Void,
    /// `++x`: the new value.
    Prefix,
    /// `x++`: the old value.
    Postfix,
}

use super::super::Result;
use super::super::frame::Frame;
use abc_core::op::{
    OP_CONVERT_D, OP_CONVERT_I, OP_DECREMENT, OP_DECREMENT_I, OP_DUP, OP_FINDPROPSTRICT,
    OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_GETSLOT, OP_INCREMENT, OP_INCREMENT_I, OP_KILL,
    OP_SETPROPERTY, OP_SETSLOT, OP_SWAP,
};
use asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Whether `e` is an `int` local (register): typed increments use
    /// `increment_i`/`decrement_i`, everything else the generic opcode.
    /// Ident facts first for local-site targets (FLEX-341 S3).
    pub(super) fn is_int_local(&self, fr: &Frame, e: &A::Expr) -> bool {
        let A::ExprKind::Ident(name) = &e.kind else {
            return false;
        };
        if !fr.locals.contains_key(name) {
            return false;
        }
        match self.fact_local_type(e) {
            Some(Some(ty)) => ty.is_name("int") && !ty.is_star(),
            _ => fr
                .local_types
                .get(name)
                .is_some_and(|t| t.is_name("int") && !t.is_star()),
        }
    }

    /// Increment opcode for `op` (+`_i` when `is_int`).
    pub(super) fn incr_op(op: A::UnOp, is_int: bool) -> u8 {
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
    pub(super) fn gen_prefix_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        operand: &A::Expr,
    ) -> Result<()> {
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&slot) = fr.act_slot_map.get(name)
        {
            let is_int = Self::act_slot_is_int(fr, name) || self.is_int_local(fr, operand);
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op1(OP_GETSLOT, slot, 0);
            fr.op0(Self::incr_op(op, is_int), 0);
            fr.op0(OP_DUP, 1);
            self.convert_local(fr, operand);
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op0(OP_SWAP, 0);
            fr.op1(OP_SETSLOT, slot, -2);
            return Ok(());
        }
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            fr.getlocal(r);
            fr.op0(Self::incr_op(op, self.is_int_local(fr, operand)), 0);
            fr.op0(OP_DUP, 1);
            self.convert_local(fr, operand);
            fr.setlocal(r);
            return Ok(());
        }
        self.gen_resolved_incr(fr, op, operand, IncrResultKind::Prefix)
    }

    /// Postfix `++`/`--` in value mode: the old value stays on the stack.
    /// Non-`int` operands convert to `Number` first (ES3 11.3.2 step 6).
    pub(super) fn gen_postfix_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        operand: &A::Expr,
    ) -> Result<()> {
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&slot) = fr.act_slot_map.get(name)
        {
            let is_int = Self::act_slot_is_int(fr, name) || self.is_int_local(fr, operand);
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op1(OP_GETSLOT, slot, 0);
            if !is_int {
                fr.op0(OP_CONVERT_D, 0);
            }
            fr.op0(OP_DUP, 1);
            fr.op0(Self::incr_op(op, is_int), 0);
            self.convert_local(fr, operand);
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op0(OP_SWAP, 0);
            fr.op1(OP_SETSLOT, slot, -2);
            return Ok(());
        }
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            let is_int = self.is_int_local(fr, operand);
            fr.getlocal(r);
            if !is_int {
                fr.op0(OP_CONVERT_D, 0);
            }
            fr.op0(OP_DUP, 1);
            fr.op0(Self::incr_op(op, is_int), 0);
            self.convert_local(fr, operand);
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
            && let Some(&slot) = fr.act_slot_map.get(name)
        {
            let is_int = Self::act_slot_is_int(fr, name) || self.is_int_local(fr, operand);
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op1(OP_GETSLOT, slot, 0);
            fr.op0(Self::incr_op(op, is_int), 0);
            if is_int {
                fr.op0(OP_CONVERT_I, 0);
            } else {
                self.convert_local(fr, operand);
            }
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            fr.op0(OP_SWAP, 0);
            fr.op1(OP_SETSLOT, slot, -2);
            return Ok(());
        }
        if let A::ExprKind::Ident(name) = &operand.kind
            && let Some(&r) = fr.locals.get(name)
        {
            let is_int = self.is_int_local(fr, operand);
            fr.getlocal(r);
            fr.op0(Self::incr_op(op, is_int), 0);
            if is_int {
                fr.op0(OP_CONVERT_I, 0);
            } else {
                self.convert_local(fr, operand);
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
    pub(super) fn gen_resolved_incr(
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
                if self.captured_var(name).is_some() {
                    Obj::Scope(self.internal_qname(name))
                } else if let Some(m) = self.own_member(name) {
                    let mn = self
                        .nostrict_ident_mn(name)
                        .unwrap_or_else(|| self.own_mn(&m));
                    if m.is_static || self.cur_static {
                        Obj::Scope(mn)
                    } else {
                        Obj::This(mn)
                    }
                } else if let Some((dotted, m)) = self.chain_member(name) {
                    let mn = self
                        .nostrict_ident_mn(name)
                        .unwrap_or_else(|| self.inherited_mn(&dotted, &m));
                    Obj::Scope(mn)
                } else {
                    let mn = match self.nostrict_ident_mn(name) {
                        Some(mn) => mn,
                        None => self.qname_public(name),
                    };
                    Obj::Scope(mn)
                }
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(name) = &selector.kind else {
                    return self.gen_legacy_incr(fr, op, target, result);
                };
                if matches!(base.kind, A::ExprKind::This) {
                    Obj::This(self.this_member_mn(name))
                } else if matches!(base.kind, A::ExprKind::Super) {
                    return self.gen_legacy_incr(fr, op, target, result);
                } else {
                    self.gen_value(fr, base)?;
                    let mn = self.member_prop_mn(fr, base, name);
                    Obj::Base(mn)
                }
            }
            _ => return self.gen_legacy_incr(fr, op, target, result),
        };
        let is_int = self.incr_target_is_int(fr, target);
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
    /// opcode. Java (`ConstantEvaluator.evaluate(IncrementNode)`,
    /// `.../semantics/ConstantEvaluator.java:1529-1531`): the base
    /// `IncrementOp`/`DecrementOp` slot is re-resolved by overload on
    /// the static type of the operand expression, with `uint`
    /// excluded from the lookup; only the `int` overload exists
    /// (`.../avmplus/GlobalBuilder.java:112,124`), so an `int`-typed
    /// target takes the `_i` opcode whatever its receiver shape
    /// (local, bare/`this.` member, typed-receiver member), and every
    /// other static type (`Number`, `uint`, `*`) keeps the generic
    /// opcode. The port's static-type machinery
    /// (`expr_static_type`/`receiver_declared_type`) already resolves
    /// locals, slots, captured vars, getter returns and library
    /// members; the fallbacks cover the shapes it cannot see
    /// (`super.`, same-file typed-receiver getters).
    pub(super) fn incr_target_is_int(&self, fr: &Frame, target: &A::Expr) -> bool {
        fn is_int_ty(t: &A::TypeRef) -> bool {
            t.is_name("int") && !t.is_star()
        }
        if let Some(ty) = self.expr_static_type(fr, target) {
            return is_int_ty(&ty);
        }
        match &target.kind {
            A::ExprKind::Ident(name) => {
                self.member_is_int(name, target.span)
                    || matches!(self.captured_var(name), Some((Some(t), _)) if is_int_ty(&t))
            }
            A::ExprKind::Member { base, selector } => {
                let A::SelectorKind::Name(field) = &selector.kind else {
                    return false;
                };
                if matches!(base.kind, A::ExprKind::This | A::ExprKind::Super) {
                    return self.member_is_int(field, target.span);
                }
                match self.expr_static_type(fr, base) {
                    Some(ty) => self.same_file_member_is_int(&ty.head(), field),
                    None => false,
                }
            }
            _ => false,
        }
    }

    /// Fallback increment for exotic targets (qualified/computed/super):
    /// the previous resolve-twice shape; the opcode still follows the
    /// same static-type rule as the resolved shape.
    pub(super) fn gen_legacy_incr(
        &mut self,
        fr: &mut Frame,
        op: A::UnOp,
        target: &A::Expr,
        result: IncrResultKind,
    ) -> Result<()> {
        let code = Self::incr_op(op, self.incr_target_is_int(fr, target));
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
                fr.free_tmp(t);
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
                fr.free_tmp(newv);
                fr.free_tmp(old);
            }
        }
        Ok(())
    }
}
