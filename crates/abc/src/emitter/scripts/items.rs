//! Script-level var/namespace items (`emit_script` helpers).

use super::super::frame::Frame;
use super::super::metadata::span_offset;
use super::super::{Result, TRAIT_CLASS, TRAIT_CONST, TRAIT_SLOT, TraitRec};
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, Multiname};
use crate::op::{
    OP_FINDPROPSTRICT, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_NEWCLASS, OP_PUSHNULL,
    OP_PUSHUNDEFINED,
};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// Script-level `var`: slot/const trait plus the runtime initializer.
    pub(super) fn emit_script_var(
        &mut self,
        v: &A::VarDef,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
        slot_id: &mut u32,
    ) -> Result<()> {
        for b in &v.bindings {
            let ns = self.pool.package_ns(pkg_uri);
            let name = self.pool.qname(ns, &b.name);
            let ty = b.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
            let (vindex, vkind) = b
                .init
                .as_ref()
                .and_then(|e| self.const_value(e))
                .unwrap_or((0, 0));
            let metadata = self.member_metadata(&v.metadata, Some(b.span.offset));
            self.scripts[script_idx].traits.push(TraitRec {
                name_idx: name,
                kind: if v.is_const { TRAIT_CONST } else { TRAIT_SLOT },
                method_flags: 0,
                data1: *slot_id,
                data2: ty,
                vindex,
                vkind,
                metadata,
            });
            *slot_id += 1;
            // Runtime initializer: `global.name = init`.
            self.dbg_set_line(frame, b.span.line);
            self.dbg_flush(frame);
            frame.getlocal(0);
            match &b.init {
                Some(e) => self.gen_value(frame, e)?,
                None => frame.op0(OP_PUSHUNDEFINED, 1),
            }
            frame.op1(OP_INITPROPERTY, name, -2);
        }
        Ok(())
    }

    /// Script-level namespace: slot trait plus the runtime initializer.
    pub(super) fn emit_script_namespace(
        &mut self,
        ns_name: &str,
        ns_value: Option<&A::Expr>,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
        slot_id: &mut u32,
    ) -> Result<()> {
        let ns = self.pool.package_ns(pkg_uri);
        let name = self.pool.qname(ns, ns_name);
        if ns_value.is_none() {
            // `public namespace X;`: a const trait whose value is the namespace
            // constant (pool kind 0x17 named X, value kind 0x08), no type, no
            // init code.
            let uri = self.pool.string(ns_name);
            let constant = self.pool.namespace(C_PACKAGE_INTERNAL_NS, uri);
            self.scripts[script_idx].traits.push(TraitRec {
                name_idx: name,
                kind: TRAIT_CONST,
                method_flags: 0,
                // Slot id 0 (unassigned): the reference numbers only slots
                // that hold a value and leaves this const's id at zero.
                data1: 0,
                data2: 0,
                vindex: constant,
                vkind: C_NAMESPACE,
                metadata: None,
            });
            return Ok(());
        }
        let ty = self.qname_public("Namespace");
        self.scripts[script_idx].traits.push(TraitRec {
            name_idx: name,
            kind: TRAIT_SLOT,
            method_flags: 0,
            data1: *slot_id,
            data2: ty,
            vindex: 0,
            vkind: 0,
            metadata: None,
        });
        *slot_id += 1;
        self.dbg_set_line(frame, ns_value.map_or(0, |e| e.span.line));
        self.dbg_flush(frame);
        frame.getlocal(0);
        self.gen_namespace_value(frame, ns_value)?;
        frame.op1(OP_INITPROPERTY, name, -2);
        Ok(())
    }

    /// Script-level interface: trait plus the publish dance. The second and
    /// subsequent entries of a multi-`implements` declaration use the
    /// class-style path (allocated slot, `getscopeobject 0`); ordinary
    /// interfaces keep slot 0 + `findpropstrict Multiname`.
    pub(super) fn emit_script_interface(
        &mut self,
        i: &A::InterfaceDef,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
        slot_id: &mut u32,
    ) -> Result<()> {
        let (ci, script_mn) = self.emit_interface(i, pkg_uri)?;
        let metadata =
            self.script_class_metadata(&i.metadata, span_offset(i.name_span.as_ref()), None);
        let class_style = self.implements_entry_ordinal >= 1;
        let slot = if class_style {
            let slot = *slot_id;
            *slot_id += 1;
            slot
        } else {
            0
        };
        self.scripts[script_idx].traits.push(TraitRec {
            name_idx: script_mn,
            kind: TRAIT_CLASS,
            method_flags: 0,
            data1: slot,
            data2: ci,
            vindex: 0,
            vkind: 0,
            metadata,
        });
        self.script_slots.insert(i.name.clone(), slot);
        // Intern the self `Multiname` at the same point as before so the
        // ordinary-interface pool order stays byte-identical.
        let find_mn = if class_style {
            None
        } else {
            let pns = self.pool.package_ns(pkg_uri);
            let name = self.pool.string(&i.name);
            let set = self.pool.ns_set(&[pns]);
            Some(
                self.pool
                    .multiname(Multiname::Multiname { name, ns_set: set }),
            )
        };
        if let Some(ns) = &i.name_span {
            self.dbg_set_line(frame, ns.line);
        }
        self.dbg_flush(frame);
        if let Some(mn) = find_mn {
            frame.op1(OP_FINDPROPSTRICT, mn, 1);
        } else {
            frame.op1(OP_GETSCOPEOBJECT, 0, 1);
        }
        frame.op0(OP_PUSHNULL, 1);
        frame.op1(OP_NEWCLASS, ci, 0);
        frame.op1(OP_INITPROPERTY, script_mn, -2);
        Ok(())
    }
}
