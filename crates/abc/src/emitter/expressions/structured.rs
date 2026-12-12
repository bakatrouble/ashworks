//! Structured expression values: XML/object literals, vectors,
//! nested functions and identifier loads.

use super::super::Result;
use super::super::frame::Frame;
use crate::op::{
    OP_ADD, OP_APPLYTYPE, OP_CONSTRUCT, OP_ESC_XELEM, OP_FINDPROPSTRICT, OP_GETPROPERTY,
    OP_NEWARRAY, OP_NEWFUNCTION, OP_PUSHSTRING,
};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// XML literal: class lookup, part pushes, `+` folds and construction.
    pub(super) fn gen_xml_value(
        &mut self,
        fr: &mut Frame,
        parts: &[A::XmlPart],
        is_list: bool,
    ) -> Result<()> {
        let cls = if is_list { "XMLList" } else { "XML" };
        let qn = self.qname_public(cls);
        // The reference resolves the class as a property and `construct`s
        // it (not `constructprop`): `findpropstrict; getproperty; …; construct`.
        fr.op1(OP_FINDPROPSTRICT, qn, 1);
        fr.op1(OP_GETPROPERTY, qn, 0);
        let mut n = 0u32;
        for part in parts {
            match part {
                A::XmlPart::Text(t) => {
                    let i = self.pool.string(t);
                    fr.op1(OP_PUSHSTRING, i, 1);
                }
                A::XmlPart::Expr(x) => {
                    self.gen_value(fr, x)?;
                    // Element context escaping (attribute embeddings
                    // share the flat part list; see module docs).
                    fr.op0(OP_ESC_XELEM, 0);
                }
            }
            n += 1;
        }
        if n == 0 {
            let i = self.pool.string("");
            fr.op1(OP_PUSHSTRING, i, 1);
            n = 1;
        }
        for _ in 1..n {
            fr.op0(OP_ADD, -1);
        }
        fr.op1(OP_CONSTRUCT, 1, -1);
        Ok(())
    }

    /// `new <T>[a, …]`: `Vector.<T>` then `construct` over items.
    pub(super) fn gen_vector_value(
        &mut self,
        fr: &mut Frame,
        ty: &A::TypeExpression,
        items: &[A::Expr],
    ) -> Result<()> {
        let vec = self.vector_callee_mn();
        Self::emit_getlex(fr, vec);
        let mn = self.type_to_mn(ty);
        self.gen_multiname_value(fr, mn)?;
        fr.op1(OP_APPLYTYPE, 1, -1);
        for it in items {
            self.gen_value(fr, it)?;
        }
        let n = items.len() as u32;
        fr.op1(OP_NEWARRAY, n, 1 - n as i32);
        // `construct 1` pops the applied class + array, pushes the
        // instance: net −1 (a phantom slot here emitted a stray
        // epilogue `pop` that underflowed — see verify regression).
        fr.op1(OP_CONSTRUCT, 1, -1);
        Ok(())
    }

    /// Closure value: reuse the pre-built method or build inline.
    /// Named function expressions take their pending entry by the same
    /// nested key as declarations (building inline instead would leave
    /// the pre-built method orphaned in the table). A named function
    /// expression binds its name in a fresh `with` object around the
    /// closure creation (reference shape): `newobject; pushwith;
    /// newfunction; dup; getscopeobject <act+1>; swap; setproperty
    /// <name>; popscope`, leaving the closure on the stack.
    pub(super) fn gen_function_value(&mut self, fr: &mut Frame, f: &A::FunctionDef) -> Result<()> {
        let scope = fr.init_scope + fr.cur_scope_extra;
        let region = self.region_path();
        let key = super::super::functions::nested_key(&region, f);
        let named = f.name.is_some();
        let emit_scope = if named { scope + 1 } else { scope };
        let mi = match fr.take_pending(key.as_ref()) {
            Some(mi) => mi,
            None => self.emit_function(f, key.as_deref(), emit_scope, true)?,
        };
        if let Some(name) = &f.name {
            fr.op1(crate::op::OP_NEWOBJECT, 0, 1);
            fr.op0(crate::op::OP_PUSHWITH, -1);
            fr.push_scope_extra(1);
            fr.op1(OP_NEWFUNCTION, mi, 1);
            fr.op0(crate::op::OP_DUP, 1);
            fr.op1(crate::op::OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
            fr.op0(crate::op::OP_SWAP, 0);
            let mn = self.qname_public(name);
            fr.op1(crate::op::OP_SETPROPERTY, mn, -2);
            fr.op0(crate::op::OP_POPSCOPE, 0);
            fr.pop_scope_extra(1);
            return Ok(());
        }
        fr.op1(OP_NEWFUNCTION, mi, 1);
        // Evaluating the nested function re-dirties the debug file
        // (the reference resets its origin after nested evaluation).
        fr.dbg.file_dirty = true;
        Ok(())
    }

    /// Identifier value: `undefined`, `arguments`, locals, else bare load.
    pub(super) fn gen_ident_value(&mut self, fr: &mut Frame, name: &str) {
        if name == "undefined"
            && !fr.locals.contains_key(name)
            && !fr.act_slot_map.contains_key(name)
        {
            // Bare `undefined` resolves through the scope chain like any
            // other global name (reference: findpropstrict + getproperty,
            // fused to getlex by the peephole), unless user-shadowed.
            let mn = self.qname_public(name);
            Self::emit_getlex(fr, mn);
        } else if (fr.filter_depth > 0 || fr.with_depth > 0)
            && let Some(mn) = self.scope_set_mn(name, false)
        {
            // Filter predicate / `with` body: bare names resolve
            // dynamically through the scope chain (optimizer-fused
            // lexical load), ahead of any static slot/local.
            Self::emit_getlex(fr, mn);
        } else if name == "arguments" && fr.act_slot_map.contains_key(name) {
            // Reserved pseudo-param slot (activation frames with a
            // direct `arguments` use).
            Self::act_load(fr, fr.act_slot_map[name]);
        } else if name == "arguments" && fr.locals.contains_key(name) {
            // Reserved arguments register (register frames).
            fr.getlocal(fr.locals[name]);
        } else if name == "arguments" {
            fr.needs_activation = true;
            let qn = self.qname_public(name);
            Self::emit_getlex(fr, qn);
        } else if fr.is_catch_param(name) {
            // Catch variable: exception object slot 1, one scope deeper
            // than the activation object (`getscopeobject act+1;
            // getslot 1`).
            fr.op1(crate::op::OP_GETSCOPEOBJECT, fr.act_depth + 1, 1);
            fr.op1(crate::op::OP_GETSLOT, 1, 0);
        } else if let Some(&slot) = fr.act_slot_map.get(name) {
            Self::act_load(fr, slot);
        } else if let Some(&r) = fr.locals.get(name) {
            fr.getlocal(r);
        } else {
            self.gen_bare_load(fr, name);
        }
    }
}
