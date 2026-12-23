//! Operators in value mode: assignment ops and `delete`.
//!
//! Binary (`binary`) and unary/increment (`unary`) shapes live in
//! the child modules.

mod binary;
mod incr;
mod null_coalesce;
mod unary;

use super::frame::{Frame, FrameKind};
use super::{EmitError, Result};
use ash_abc_core::op::{
    OP_DELETEPROPERTY, OP_DUP, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_KILL, OP_POP,
    OP_PUSHFALSE, OP_SETPROPERTY, OP_SETSLOT,
};
use ash_asc_parser::ast as A;

impl super::Emitter<'_> {
    pub(in crate::emitter) fn gen_assign_value(
        &mut self,
        fr: &mut Frame,
        op: A::AssignOp,
        target: &A::Expr,
        value: &A::Expr,
    ) -> Result<()> {
        if op == A::AssignOp::Eq {
            // Value position (reference `AssignmentNode`): the store keeps the
            // raw value in a temp, and that temp is reloaded as the value:
            // `…; value; dup; setlocal t; <store>; getlocal t; kill t`.
            let qualified_ns = matches!(&target.kind, A::ExprKind::Qualified(q) if self.bare_ns_qualifier(fr, q).is_some());
            if qualified_ns
                || matches!(
                    target.kind,
                    A::ExprKind::Ident(_) | A::ExprKind::Member { .. }
                )
            {
                let t = fr.tmp();
                self.gen_assign_eq_stmt(fr, target, value, Some(t))?;
                fr.getlocal(t);
                fr.asm.u8(OP_KILL);
                fr.asm.u30(t);
                fr.free_tmp(t);
                return Ok(());
            }
            self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
            let t = fr.tmp();
            fr.setlocal(t);
            fr.getlocal(t);
            self.gen_store_top(fr, target)?;
            self.gen_target_value(fr, target)?;
            fr.free_tmp(t);
            return Ok(());
        }
        // Slot compound in value position: activation object first, raw
        // result dup'd to a temp (reloaded as the value), converted
        // copy stored, temp killed.
        if let A::ExprKind::Ident(name) = &target.kind
            && let Some(&slot) = fr.act_slot_map.get(name)
        {
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
            Self::act_load(fr, slot);
            self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
            Self::emit_assign_op(fr, op);
            fr.sd(-1);
            fr.op0(OP_DUP, 1);
            let t = fr.tmp();
            fr.setlocal(t);
            self.convert_local(fr, target);
            fr.op1(OP_SETSLOT, slot, -2);
            fr.getlocal(t);
            fr.asm.u8(OP_KILL);
            fr.asm.u30(t);
            fr.free_tmp(t);
            return Ok(());
        }
        if self.gen_compound_value_object_first(fr, op, target, value)? {
            return Ok(());
        }
        // Compound: load, apply, store, reload.
        self.gen_target_value(fr, target)?;
        self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
        Self::emit_assign_op(fr, op);
        fr.sd(-1);
        if let A::ExprKind::Ident(name) = &target.kind
            && fr.locals.contains_key(name)
        {
            self.convert_local(fr, target);
        }
        let t = fr.tmp();
        fr.setlocal(t);
        fr.getlocal(t);
        self.gen_store_top(fr, target)?;
        self.gen_target_value(fr, target)?;
        fr.free_tmp(t);
        Ok(())
    }

    /// Object-first compound in value position (reference shape):
    /// base twice around the load, dup the result to a temp, store,
    /// reload the temp, kill it. Member targets and bare members.
    /// Returns `false` when neither shape applies.
    fn gen_compound_value_object_first(
        &mut self,
        fr: &mut Frame,
        op: A::AssignOp,
        target: &A::Expr,
        value: &A::Expr,
    ) -> Result<bool> {
        // Object-first compound in value position (reference shape):
        // base twice around the load, dup the result to a temp, store,
        // reload the temp, kill it. Member targets and bare members.
        if let A::ExprKind::Member { base, selector } = &target.kind
            && let A::SelectorKind::Name(n) = &selector.kind
            && !matches!(base.kind, A::ExprKind::Super)
        {
            let mn = if matches!(base.kind, A::ExprKind::This) {
                self.this_member_mn(n)
            } else {
                self.member_prop_mn(fr, base, n)
            };
            self.gen_value(fr, base)?;
            self.gen_value(fr, base)?;
            fr.op1(OP_GETPROPERTY, mn, 0);
            self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
            Self::emit_assign_op(fr, op);
            fr.sd(-1);
            fr.op0(OP_DUP, 1);
            let t = fr.tmp();
            fr.setlocal(t);
            // Same `is_ctor && node.isThis()` const-init rule as statement
            // position (CodeGenerator.java:1265): value-position compound
            // stores to a `this` member initialize in a constructor.
            let store = if matches!(base.kind, A::ExprKind::This) && fr.kind == FrameKind::Ctor {
                OP_INITPROPERTY
            } else {
                OP_SETPROPERTY
            };
            fr.op1(store, mn, -2);
            fr.getlocal(t);
            fr.asm.u8(OP_KILL);
            fr.asm.u30(t);
            fr.free_tmp(t);
            return Ok(true);
        }
        if let A::ExprKind::Ident(name) = &target.kind
            && !fr.locals.contains_key(name)
            && !fr.act_slot_map.contains_key(name)
            && !fr.is_catch_param(name)
            && fr.with_depth == 0
            && self.captured_var(name).is_none()
            && (self.own_member(name).is_some() || self.chain_member(name).is_some())
        {
            let shape = self.bare_store_shape(name);
            Self::store_head(fr, &shape);
            self.gen_target_value(fr, target)?;
            self.gen_value_expected(fr, value, Some(Self::star_ty(value)))?;
            Self::emit_assign_op(fr, op);
            fr.sd(-1);
            fr.op0(OP_DUP, 1);
            let t = fr.tmp();
            fr.setlocal(t);
            self.emit_store_for_shape(fr, &shape);
            fr.getlocal(t);
            fr.asm.u8(OP_KILL);
            fr.asm.u30(t);
            fr.free_tmp(t);
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::emitter) fn gen_delete(&mut self, fr: &mut Frame, x: &A::Expr) -> Result<()> {
        if let A::ExprKind::Member { base, selector } = &x.kind {
            if matches!(base.kind, A::ExprKind::Super) {
                return Err(EmitError::CannotDeleteSuperProperty { span: x.span });
            }
            match &selector.kind {
                A::SelectorKind::Name(n) => {
                    self.gen_value(fr, base)?;
                    let mn = if matches!(base.kind, A::ExprKind::This) && self.fn_depth > 0 {
                        self.scope_set_mn(n, false)
                            .unwrap_or_else(|| self.member_prop_mn(fr, base, n))
                    } else {
                        self.member_prop_mn(fr, base, n)
                    };
                    fr.op1(OP_DELETEPROPERTY, mn, 0);
                }
                A::SelectorKind::Computed(k) => {
                    self.gen_value(fr, base)?;
                    self.gen_value(fr, k)?;
                    let mn = self.late_scope_mn();
                    fr.op1(OP_DELETEPROPERTY, mn, -1);
                }
                _ => {
                    self.gen_value(fr, base)?;
                    let mn = self.selector_mn(fr, selector)?;
                    fr.op1(OP_DELETEPROPERTY, mn, 0);
                }
            }
        } else {
            // `delete x` on a plain reference: keep it decodable.
            self.gen_value(fr, x)?;
            fr.op0(OP_POP, -1);
            fr.op0(OP_PUSHFALSE, 1);
        }
        Ok(())
    }
}
