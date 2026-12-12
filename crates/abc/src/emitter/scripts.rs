//! Script-level emission: packages, script traits and the script-init dance.

use super::frame::Frame;
use super::functions::qualify_debug;
use super::metadata::span_offset;
use super::namespaces::qualify_pkg;
use super::{
    ImportScope, Result, ScriptRec, TRAIT_CLASS, TRAIT_CONST, TRAIT_FUNCTION, TRAIT_SLOT, TraitRec,
    split_dotted,
};
use crate::constant_pool::{C_NAMESPACE, C_PACKAGE_INTERNAL_NS, Multiname};
use crate::op::{
    OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_NEWCLASS, OP_POP,
    OP_POPSCOPE, OP_PUSHNULL, OP_PUSHSCOPE, OP_PUSHUNDEFINED, OP_RETURNVOID,
};
use asc_frontend::ast as A;
use std::collections::HashMap;

impl super::Emitter<'_> {
    pub(super) fn emit_script(
        &mut self,
        uri: &str,
        items: &[A::Stmt],
        explicit: HashMap<String, String>,
    ) -> Result<()> {
        self.imports = ImportScope {
            package: uri.to_string(),
            explicit,
        };
        let script_idx = self.scripts.len();
        self.scripts.push(ScriptRec {
            init: 0,
            traits: Vec::new(),
        });

        // Method table order mirrors the reference backend: every class
        // (and its members) is built before the script-init method, which
        // is reserved last. The region stack carries the package for
        // script-level debug names.
        self.regions.push(uri.to_string());
        self.script_slots.clear();
        self.cur_static = false;
        let mut frame = Frame::new(0, true);
        frame.init_scope = 1;
        Self::prologue(&mut frame, true);
        let mut next_slot: u32 = 1;
        for stmt in items {
            self.emit_script_item(stmt, uri, script_idx, &mut frame, &mut next_slot)?;
        }
        self.regions.pop();

        let init = self.reserve_method();
        self.scripts[script_idx].init = init;
        // Script-init carries the same `""` leftover as cinit (the reference
        // names it likewise; dedups with the existing entry).
        self.record_method(init, Some(""), None, &[], 0, false);
        self.pool.intern_empty_residue();

        while frame.cur_depth > 0 {
            frame.op0(OP_POP, -1);
        }
        frame.op0(OP_RETURNVOID, 0);
        self.finish_frame(init, frame, 1)?;
        self.imports = ImportScope::default();
        Ok(())
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "script-item context (package, script, frame, slot) threads through every arm"
    )]
    pub(super) fn emit_script_item(
        &mut self,
        stmt: &A::Stmt,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
        slot_id: &mut u32,
    ) -> Result<()> {
        // Note: no eager package-namespace creation here — it interns lazily
        // at first use so the pool order matches the reference.
        match stmt {
            A::Stmt::Class(c) => self.emit_script_class(c, pkg_uri, script_idx, frame, slot_id),
            A::Stmt::Interface(i) => self.emit_script_interface(i, pkg_uri, script_idx, frame),
            A::Stmt::Function(f) => self.emit_script_function(f, pkg_uri, script_idx, slot_id),
            A::Stmt::Var(v) => self.emit_script_var(v, pkg_uri, script_idx, frame, slot_id),
            A::Stmt::NamespaceDef {
                name: ns_name,
                value: ns_value,
                ..
            } => self.emit_script_namespace(
                ns_name,
                ns_value.as_ref(),
                pkg_uri,
                script_idx,
                frame,
                slot_id,
            ),
            A::Stmt::Import(_)
            | A::Stmt::Include(_)
            | A::Stmt::UseNamespace { .. }
            | A::Stmt::UsePragma(_)
            | A::Stmt::BinaryDef(_)
            | A::Stmt::Error(_) => Ok(()),
            _ => self.gen_stmt(frame, stmt),
        }
    }

    /// Script-level class: trait entry plus the script-init dance (base
    /// chain scopes, `newclass`, publish).
    fn emit_script_class(
        &mut self,
        c: &A::ClassDef,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
        slot_id: &mut u32,
    ) -> Result<()> {
        let (ci, script_mn) = self.emit_class(c, pkg_uri)?;
        // Placeholder (forward-referenced) classes publish in slot 0;
        // normally defined classes take the next script slot. A
        // placeholder never consumes a slot (its `var_index` was never
        // assigned: slot `0` is the "unresolved" marker).
        let placeholder = self.placeholders.contains(&qualify_pkg(pkg_uri, &c.name));
        let slot = if placeholder {
            0
        } else {
            let slot = *slot_id;
            *slot_id += 1;
            slot
        };
        let ctor_offset = super::metadata::ctor_name_offset(c);
        let metadata =
            self.script_class_metadata(&c.metadata, span_offset(c.name_span.as_ref()), ctor_offset);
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
        self.script_slots.insert(c.name.clone(), slot);
        // Script-init dance: resolve the base chain (most-ancestral
        // first), opening one scope per link, resolve the direct base
        // once more, make the class, close the scopes, publish it.
        // This mirrors `pushStaticScopesHelper` + the doubled base
        // resolution in `CodeGenerator.evaluate(ClassDefinitionNode)`:
        // the scope object for the trailing `initproperty` comes first
        // (a runtime self-`Multiname` lookup for placeholder classes,
        // else scope 0), then every chain entry (direct base included)
        // gets `findpropstrict`/`getproperty`/`pushscope`, then the base
        // is resolved once more (`findpropstrict`/`getproperty`),
        // `newclass` runs, and `links + 1` scopes pop.
        let chain = self.class_chain(pkg_uri, &c.name);
        // Links: every chain entry except self and the direct base
        // (`chain[..len-2]`; `Object` stays a link when an explicit base
        // walks through it — only implicit/`extends Object` roots yield
        // no links).
        let links: Vec<&str> = if chain.len() >= 2 {
            chain[..chain.len() - 2]
                .iter()
                .map(String::as_str)
                .collect()
        } else {
            Vec::new()
        };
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
            let set = self.pool.ns_set(&[pns]);
            let name = self.pool.string(&c.name);
            let _ = self
                .pool
                .multiname(Multiname::Multiname { name, ns_set: set });
        }
        for link in &links {
            let (pkg, short) = split_dotted(link);
            chain_mns.push(self.pool.qname_name_first(pkg, short));
        }
        let base_mn = match &c.base {
            Some(t) => self.type_to_mn(t),
            None => self.qname_public("Object"),
        };
        // Leading scope object for the final `initproperty`: placeholder
        // (forward-referenced) classes resolve it with a runtime
        // self-`Multiname` lookup over the package set (`findpropstrict`
        // with no `getproperty`/`pushscope` — its value waits on the
        // stack for the trailing `initproperty`); normally defined
        // classes read scope 0.
        if placeholder {
            let pns = self.pool.package_ns(pkg_uri);
            let set = self.pool.ns_set(&[pns]);
            let name = self.pool.string(&c.name);
            let self_mn = self
                .pool
                .multiname(Multiname::Multiname { name, ns_set: set });
            frame.op1(OP_FINDPROPSTRICT, self_mn, 1);
        } else {
            frame.op1(OP_GETSCOPEOBJECT, 0, 1);
        }
        for nm in &chain_mns {
            frame.op1(OP_FINDPROPSTRICT, *nm, 1);
            frame.op1(OP_GETPROPERTY, *nm, 0);
            frame.op0(OP_PUSHSCOPE, -1);
            frame.push_scope_extra(1);
        }
        // Doubled direct-base resolution (the reference backend emits the
        // unfolded pair; the PostLink peephole folds each
        // `findprop`/`getprop` pair to `getlex` at merge time — the fold
        // lives in the merge, not the emitter, so raw unit images keep
        // their pre-optimization shape).
        frame.op1(OP_FINDPROPSTRICT, base_mn, 1);
        frame.op1(OP_GETPROPERTY, base_mn, 0);
        frame.op0(OP_PUSHSCOPE, -1);
        frame.push_scope_extra(1);
        frame.op1(OP_FINDPROPSTRICT, base_mn, 1);
        frame.op1(OP_GETPROPERTY, base_mn, 0);
        frame.op1(OP_NEWCLASS, ci, 0);
        for _ in 0..=links.len() {
            frame.op0(OP_POPSCOPE, 0);
            frame.pop_scope_extra(1);
        }
        frame.op1(OP_INITPROPERTY, script_mn, -2);
        Ok(())
    }

    /// Script-level interface: trait entry plus the find-and-publish dance.
    fn emit_script_interface(
        &mut self,
        i: &A::InterfaceDef,
        pkg_uri: &str,
        script_idx: usize,
        frame: &mut Frame,
    ) -> Result<()> {
        let (ci, script_mn) = self.emit_interface(i, pkg_uri)?;
        let metadata =
            self.script_class_metadata(&i.metadata, span_offset(i.name_span.as_ref()), None);
        self.scripts[script_idx].traits.push(TraitRec {
            name_idx: script_mn,
            kind: TRAIT_CLASS,
            method_flags: 0,
            // Interfaces take slot 0 (reference quirk).
            data1: 0,
            data2: ci,
            vindex: 0,
            vkind: 0,
            metadata,
        });
        self.script_slots.insert(i.name.clone(), 0);
        // Interface dance: find the name, no base, publish it.
        let find_mn = {
            let pns = self.pool.package_ns(pkg_uri);
            let name = self.pool.string(&i.name);
            let set = self.pool.ns_set(&[pns]);
            self.pool
                .multiname(Multiname::Multiname { name, ns_set: set })
        };
        frame.op1(OP_FINDPROPSTRICT, find_mn, 1);
        frame.op0(OP_PUSHNULL, 1);
        frame.op1(OP_NEWCLASS, ci, 0);
        frame.op1(OP_INITPROPERTY, script_mn, -2);
        Ok(())
    }

    /// Script-level function: trait entry for the method.
    fn emit_script_function(
        &mut self,
        f: &A::FunctionDef,
        pkg_uri: &str,
        script_idx: usize,
        slot_id: &mut u32,
    ) -> Result<()> {
        let region = self.region_path();
        let func_name = f.name.clone().unwrap_or_default();
        let dbg = qualify_debug(&region, None, &func_name, f.is_getter, f.is_setter);
        let mi = self.emit_function(f, Some(&dbg), 1, false)?;
        let ns = self.pool.package_ns(pkg_uri);
        let name = self.pool.qname(ns, &func_name);
        let metadata = self.member_metadata(&f.metadata, span_offset(f.name_span.as_ref()));
        self.scripts[script_idx].traits.push(TraitRec {
            name_idx: name,
            kind: TRAIT_FUNCTION,
            method_flags: 0,
            data1: *slot_id,
            data2: mi,
            vindex: 0,
            vkind: 0,
            metadata,
        });
        *slot_id += 1;
        Ok(())
    }

    /// Script-level `var`: slot/const trait plus the runtime initializer.
    fn emit_script_var(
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
    fn emit_script_namespace(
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
