//! `new <bare identifier>()` dispatch, split out of `calls.rs` to keep
//! that file under the repo's 400-line cap.
//!
//! Java map: `CodeGenerator.evaluate(CallExpressionNode)` picks
//! `DISP_CallClosure` for a local register value and
//! `DISP_ConstructProperty` for a dotref/lexref member
//! (`CodeGenerator.java:854,866,1082`); the latter emits `constructprop`
//! on the loaded `this` (`ActionBlockEmitter.java:4618`).

use super::Result;
use super::frame::Frame;
use crate::op::{OP_CONSTRUCT, OP_CONSTRUCTPROP, OP_FINDPROPSTRICT};
use asc_frontend::ast as A;

impl super::Emitter<'_> {
    pub(super) fn gen_new_ident(
        &mut self,
        fr: &mut Frame,
        callee: &A::Expr,
        name: &str,
        args: &[A::Expr],
        n: u32,
    ) -> Result<()> {
        // A local (register or activation slot) holding a class value
        // constructs off the loaded value; a bare *instance* member is a
        // dotref and must construct through `this`.
        let local_value = fr.locals.contains_key(name) || fr.act_slot_map.contains_key(name);
        let own = self.own_member(name);
        let slot_value = own.as_ref().is_some_and(|m| {
            m.kind != super::TRAIT_METHOD
                && m.kind != super::TRAIT_GETTER
                && m.kind != super::TRAIT_SETTER
        });
        if slot_value
            && !local_value
            && let Some(m) = own.as_ref()
            && !m.is_static
            && self.fn_depth == 0
        {
            let mn = self.own_mn(m);
            fr.getlocal(0);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
            return Ok(());
        }
        if local_value || slot_value {
            self.gen_value(fr, callee)?;
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CONSTRUCT, n, -(n as i32));
            return Ok(());
        }
        // `new C(...)`: resolve through imports/same-file classes to the
        // qualified multiname; unresolvable names keep the public shape.
        let (ns_uri, short) = self.resolve_type_name(name);
        let mn = if ns_uri.is_empty() {
            self.qname_public(&short)
        } else {
            self.pool.qname_name_first(&ns_uri, &short)
        };
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        for a in args {
            self.gen_value(fr, a)?;
        }
        fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
        Ok(())
    }
}
