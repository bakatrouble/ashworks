//! `new <bare identifier>()` dispatch, split out of `calls.rs` to keep
//! that file under the repo's 400-line cap.
//!
//! Java map: `CodeGenerator.evaluate(CallExpressionNode)` picks
//! `DISP_CallClosure` for a local register value and
//! `DISP_ConstructProperty` for a dotref/lexref member
//! (`CodeGenerator.java:854,866,1082`); the latter emits `constructprop`
//! on the loaded `this` (`ActionBlockEmitter.java:4618`). A reference to
//! the enclosing class from a static member or class initializer is
//! instead `is_cinit_ref` (`CodeGenerator.java:830,5049`): `LoadThis()`
//! plus closure construct (`ActionBlockEmitter.java:4940,4540`).

use super::Result;
use super::frame::Frame;
use ash_abc_core::op::{OP_CONSTRUCT, OP_CONSTRUCTPROP, OP_FINDPROPSTRICT};
use ash_asc_parser::ast as A;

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
        // `is_cinit_ref` (CodeGenerator.java:830,5049): inside a static
        // member or class initializer, the enclosing class name resolves
        // to the class object held in `this` instead of a scope property.
        // Java loads it with `LoadThis()` and dispatches
        // `DISP_ConstructClosure` (CodeGenerator.java:836,839), emitting
        // `getlocal_0; construct n` (ActionBlockEmitter.java:4940,4540).
        if self.cur_static
            && self.fn_depth == 0
            && self.captured_var(name).is_none()
            && self.cur_class.as_ref().is_some_and(|c| c.short == name)
        {
            fr.getlocal(0);
            for a in args {
                self.gen_value(fr, a)?;
            }
            fr.op1(OP_CONSTRUCT, n, -(n as i32));
            return Ok(());
        }
        // `new C(...)`: resolve through imports/same-file classes to the
        // qualified multiname; unresolvable names keep the public shape.
        // Under `-strict=false` the callee identifier resolves over the
        // enclosing scope set plus its explicit import's package.
        let mn = if let Some(mn) = self.nostrict_ident_mn(name) {
            mn
        } else {
            let (ns_uri, short) = self.resolve_type_name(name);
            if ns_uri.is_empty() {
                self.qname_public(&short)
            } else {
                self.pool.qname_package(&ns_uri, &short)
            }
        };
        fr.op1(OP_FINDPROPSTRICT, mn, 1);
        for a in args {
            self.gen_value(fr, a)?;
        }
        fr.op2(OP_CONSTRUCTPROP, mn, n, -(n as i32));
        Ok(())
    }
}
