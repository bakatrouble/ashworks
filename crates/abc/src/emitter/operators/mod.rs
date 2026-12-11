//! Operators in value mode: assignment ops and `delete`.
//!
//! Binary (`binary`) and unary/increment (`unary`) shapes live in
//! the child modules.

mod binary;
mod unary;

use super::frame::Frame;
use super::{err, Result};
use crate::constant_pool::Multiname;
use crate::op::{OP_DELETEPROPERTY, OP_KILL, OP_POP, OP_PUSHFALSE};
use asc_frontend::ast as A;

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
            if matches!(
                target.kind,
                A::ExprKind::Ident(_) | A::ExprKind::Member { .. }
            ) {
                let t = fr.tmp();
                self.gen_assign_eq_stmt(fr, target, value, Some(t))?;
                fr.getlocal(t);
                fr.asm.u8(OP_KILL);
                fr.asm.u30(t);
                fr.free_tmp(t);
                return Ok(());
            }
            self.gen_value(fr, value)?;
            let t = fr.tmp();
            fr.setlocal(t);
            fr.getlocal(t);
            self.gen_store_top(fr, target)?;
            self.gen_target_value(fr, target)?;
            return Ok(());
        }
        // Compound: load, apply, store, reload.
        self.gen_target_value(fr, target)?;
        self.gen_value(fr, value)?;
        Self::emit_assign_op(fr, op);
        fr.sd(-1);
        if let A::ExprKind::Ident(name) = &target.kind {
            if fr.locals.contains_key(name) {
                self.convert_local(fr, name);
            }
        }
        let t = fr.tmp();
        fr.setlocal(t);
        fr.getlocal(t);
        self.gen_store_top(fr, target)?;
        self.gen_target_value(fr, target)?;
        Ok(())
    }

    pub(in crate::emitter) fn gen_delete(&mut self, fr: &mut Frame, x: &A::Expr) -> Result<()> {
        if let A::ExprKind::Member { base, selector } = &x.kind {
            if matches!(base.kind, A::ExprKind::Super) {
                return Err(err("cannot delete super property"));
            }
            match &selector.kind {
                A::SelectorKind::Name(n) => {
                    self.gen_value(fr, base)?;
                    let mn = self.prop_mn(n, false);
                    fr.op1(OP_DELETEPROPERTY, mn, 0);
                }
                A::SelectorKind::Computed(k) => {
                    self.gen_value(fr, base)?;
                    self.gen_value(fr, k)?;
                    let pns = self.pool.public_ns();
                    let set = self.pool.ns_set(&[pns]);
                    let mn = self.pool.multiname(Multiname::MultinameL { ns_set: set });
                    fr.op1(OP_DELETEPROPERTY, mn, -1);
                }
                _ => {
                    self.gen_value(fr, base)?;
                    let mn = self.selector_mn(selector)?;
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
