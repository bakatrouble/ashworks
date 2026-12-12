//! Script-level namespace definitions: slot trait plus runtime init.

use super::frame::Frame;
use super::{Result, TRAIT_CONST, TRAIT_SLOT, TraitRec};
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS};
use crate::op::OP_INITPROPERTY;
use asc_frontend::ast as A;

impl super::Emitter<'_> {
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
        frame.getlocal(0);
        self.gen_namespace_value(frame, ns_value)?;
        frame.op1(OP_INITPROPERTY, name, -2);
        Ok(())
    }
}
