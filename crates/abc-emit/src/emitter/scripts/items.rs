//! Script-level var/namespace items (`emit_script` helpers).

use super::super::frame::Frame;
use super::super::metadata::span_offset;
use super::super::{Result, TRAIT_CLASS, TRAIT_CONST, TRAIT_SLOT, TraitRec};
use ash_abc_core::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, Multiname};
use ash_abc_core::op::{
    OP_FINDPROPSTRICT, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_NEWCLASS, OP_PUSHNULL,
    OP_PUSHUNDEFINED,
};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Multiname for the doubled direct-base resolution in the
    /// script-init dance (`CodeGenerator.java:4366-4378`:
    /// `baseclass.evaluate` then `NewClassObject`): a base the
    /// joint compile resolved to a `QName` (explicit import,
    /// dotted path, same-file or census row) re-evaluates as that
    /// `QName`. Only an unresolved base name stays over the
    /// package definition's scope set
    /// (`CodeGenerator.java:4390-4393` pushes
    /// `node.pkgdef.used_namespaces` for the class evaluation).
    /// A scope-set `Multiname` for a resolved base can match a
    /// same-named trait in the wrong namespace (e.g. the
    /// not-yet-published top-level class trait) and fail the
    /// lookup in strict players.
    pub(super) fn doubled_base_mn(&mut self, c: &A::ClassDef, pkg_uri: &str, base_mn: u32) -> u32 {
        if self.strict {
            return base_mn;
        }
        match &c.base {
            Some(t) if !t.is_star() && self.resolve_type_name_opt(&t.head()).is_some() => base_mn,
            Some(t) if t.is_star() => self.package_scope_mn(pkg_uri, "*"),
            Some(t) => {
                let short = t
                    .last_segment()
                    .map_or_else(|| "Object".to_string(), |s| s.to_string());
                self.package_scope_mn(pkg_uri, &short)
            }
            None => self.package_scope_mn(pkg_uri, "Object"),
        }
    }

    /// Pre-intern chain links (name-first) plus the direct base so the
    /// self-`Multiname` interns in reference pool order; placeholder
    /// classes intern their self lookup first.
    pub(super) fn preintern_chain(
        &mut self,
        c: &A::ClassDef,
        pkg_uri: &str,
        links: &[&str],
        placeholder: bool,
        embed_css_asset: bool,
    ) -> (Vec<u32>, u32) {
        // Pre-intern the links (name-first, like the reference property
        // lookup) plus the base (dedups with the class-record super, so
        // its interning order never moves) so the self `Multiname`
        // interns after them (reference pool order).
        let mut chain_mns = Vec::new();
        // A forward-referenced (placeholder) class looks itself up by name,
        // so its self `Multiname` interns before the ancestor links (the
        // reference pool order: base, self, ancestors). Other classes keep
        // links first.
        if placeholder {
            let pns = self.pool.package_ns(pkg_uri);
            if embed_css_asset {
                let _ = self.pool.qname(pns, &c.name);
            } else {
                let set = self.pool.ns_set(&[pns]);
                let name = self.pool.string(&c.name);
                let _ = self
                    .pool
                    .multiname(Multiname::Multiname { name, ns_set: set });
            }
        }
        for link in links {
            let qname = ash_ids::QName::parse_dotted(link);
            chain_mns.push(
                self.pool
                    .qname_package(qname.package().as_str(), qname.local().as_str()),
            );
        }
        let base_mn = match &c.base {
            Some(t) => self.type_to_mn(t),
            None => self.qname_public("Object"),
        };
        (chain_mns, base_mn)
    }

    /// Seed script-var typerefs into the `$init` frame:
    /// the reference evaluates script-level vars through the same
    /// `VariableBindingNode` slot path as any var
    /// (`FlowAnalyzer.java:3180`), so typed script-var receivers
    /// resolve statically. First non-`*` typeref per name wins
    /// (slot-global); `emit_script_var` overwrites at
    /// each declaration point like `gen_var_decl`.
    pub(super) fn seed_script_var_types(frame: &mut Frame, items: &[A::Stmt]) {
        for stmt in items {
            if let A::StmtKind::Var(v) = &stmt.kind {
                for b in &v.bindings {
                    if !frame.local_types.contains_key(&b.name)
                        && let Some(ty) = &b.ty
                        && !ty.is_star()
                    {
                        frame.local_types.insert(b.name, ty.clone());
                    }
                }
            }
        }
    }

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
            let trait_idx = self.scripts[script_idx].traits.len();
            self.defer_member_metadata(script_idx, trait_idx, &v.metadata, Some(b.span.offset));
            self.scripts[script_idx].traits.push(TraitRec {
                name_idx: name,
                kind: if v.is_const { TRAIT_CONST } else { TRAIT_SLOT },
                method_flags: 0,
                data1: *slot_id,
                data2: ty,
                vindex,
                vkind,
                metadata: None,
            });
            *slot_id += 1;
            // Declaration-point typeref, mirroring
            // `gen_var_decl`: a non-`*` annotation overwrites the
            // entry-seeded type for later `$init` uses.
            if let Some(ty) = &b.ty
                && !ty.is_star()
            {
                frame.local_types.insert(b.name, ty.clone());
            }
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
        let trait_idx = self.scripts[script_idx].traits.len();
        self.defer_script_class_metadata(
            script_idx,
            trait_idx,
            &i.metadata,
            span_offset(i.name_span.as_ref()),
            None,
        );
        let class_style = self.implements_entry_ordinal >= 1 || self.script_iface_alloc;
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
            metadata: None,
        });
        self.script_slots.insert(i.name, slot);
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
