//! Structured expression values: XML/object literals, vectors,
//! nested functions and identifier loads.

use super::super::Result;
use super::super::frame::Frame;
use crate::op::{
    OP_ADD, OP_APPLYTYPE, OP_CONSTRUCT, OP_ESC_XELEM, OP_FINDPROPSTRICT, OP_GETPROPERTY,
    OP_NEWARRAY, OP_NEWFUNCTION, OP_PUSHSTRING, OP_PUSHUNDEFINED,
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
        let vec = self.qname_public("Vector");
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
    /// the pre-built method orphaned in the table).
    pub(super) fn gen_function_value(&mut self, fr: &mut Frame, f: &A::FunctionDef) -> Result<()> {
        let scope = fr.init_scope;
        let region = self.region_path();
        let key = super::super::functions::nested_key(&region, f);
        let mi = match fr.take_pending(key.as_ref()) {
            Some(mi) => mi,
            None => self.emit_function(f, key.as_deref(), scope, true)?,
        };
        fr.op1(OP_NEWFUNCTION, mi, 1);
        // Evaluating the nested function re-dirties the debug file
        // (the reference resets its origin after nested evaluation).
        fr.dbg.file_dirty = true;
        Ok(())
    }

    /// Identifier value: `undefined`, `arguments`, locals, else bare load.
    pub(super) fn gen_ident_value(&mut self, fr: &mut Frame, name: &str) {
        if name == "undefined" {
            fr.op0(OP_PUSHUNDEFINED, 1);
        } else if fr.filter_depth > 0
            && let Some(mn) = self.scope_set_mn(name, false)
        {
            // Filter predicate: bare names resolve dynamically through
            // the `with` scope (optimizer-fused lexical load).
            Self::emit_getlex(fr, mn);
        } else if name == "arguments" {
            fr.needs_activation = true;
            let qn = self.qname_public(name);
            Self::emit_getlex(fr, qn);
        } else if let Some(&slot) = fr.act_slot_map.get(name) {
            Self::act_load(fr, slot);
        } else if let Some(&r) = fr.locals.get(name) {
            fr.getlocal(r);
        } else {
            self.gen_bare_load(fr, name);
        }
    }
}
