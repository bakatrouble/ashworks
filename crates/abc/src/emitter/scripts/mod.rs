//! Script-level emission: packages, script traits and the script-init dance.

use super::frame::Frame;
use super::functions::qualify_debug;
use super::metadata::span_offset;
use super::namespaces::qualify_pkg;
use super::{ImportScope, Result, ScriptRec, TRAIT_CLASS, TRAIT_FUNCTION, TraitRec, split_dotted};
use crate::constant_pool::Multiname;
use crate::op::{
    OP_COERCE_A, OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_KILL,
    OP_NEWCLASS, OP_POP, OP_POPSCOPE, OP_PUSHSCOPE, OP_RETURNVALUE, OP_RETURNVOID,
};
use asc_frontend::ast as A;
use std::collections::HashMap;

mod items;

impl super::Emitter<'_> {
    #[allow(
        clippy::too_many_arguments,
        reason = "script emission context (package, items, imports, source) threads through every arm"
    )]
    pub(super) fn emit_script(
        &mut self,
        uri: &str,
        items: &[A::Stmt],
        explicit: HashMap<String, String>,
        wildcard_packages: Vec<String>,
        last_import_line: Option<u32>,
        source_name: Option<String>,
        package_line: Option<u32>,
    ) -> Result<()> {
        self.imports = ImportScope {
            package: uri.to_string(),
            explicit,
            wildcard_packages,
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
        let _ = last_import_line;
        if let Some(n) = source_name {
            self.set_source_name(Some(n));
        }
        self.regions.push(uri.to_string());
        self.script_slots.clear();
        self.cur_static = false;
        let mut frame = self.new_frame(0, true);
        frame.init_scope = 1;
        // `$init` starts cleared (no flush at the prologue); its first
        // positioned item flushes file/line before its dance ops.
        self.dbg_begin(&mut frame, 0, false);
        Self::prologue(&mut frame, true);
        // Top-level expression statements run in the reference's
        // statements phase (after class definitions): each stores its
        // coerced value to the completion-value temp, which the script
        // init returns (`definesCV`/`temp_cv_reg` in the reference
        // program generator). Omitted `trace(...)` statements are
        // dropped by the parser there, so they never count.
        let defines_cv = items.iter().any(|s| {
            matches!(s, A::Stmt::Expr(e) if !(self.omit_trace && super::statements::is_bare_trace_call(e)))
        });
        let cv_temp = if defines_cv { Some(frame.tmp()) } else { None };
        let mut next_slot: u32 = 1;
        let mut deferred: Vec<&A::Expr> = Vec::new();
        for stmt in items {
            match stmt {
                A::Stmt::Expr(e) if self.omit_trace && super::statements::is_bare_trace_call(e) => {
                }
                A::Stmt::Expr(e) => deferred.push(e),
                _ => self.emit_script_item(stmt, uri, script_idx, &mut frame, &mut next_slot)?,
            }
        }
        for e in &deferred {
            self.gen_value(&mut frame, e)?;
            frame.op0(OP_COERCE_A, 0);
            frame.setlocal(cv_temp.unwrap_or(0));
        }
        self.regions.pop();
        // Trailing flush = last import line (Flex evaluates the imports
        // last in `$init`, re-dirtying the file) — only when imports exist.
        // Packaged imports arrive via `last_import_line` (they are not
        // statement items); script-level ones ride along in `items`.
        let last_import = last_import_line.or_else(|| {
            items.iter().rev().find_map(|s| match s {
                A::Stmt::Import(i) => Some(i.span.line),
                _ => None,
            })
        });
        // Identity-mapped units with a pending dance-trailing position
        // (see `emit_script_class`) keep it: the trailing flush below
        // emits that line alone, no re-dirtied file.
        let dance_trailing = self.line_map.is_none() && frame.dbg.dirty && !frame.dbg.file_dirty;
        if let Some(line) = last_import.filter(|_| !dance_trailing) {
            self.dbg_set_line(&mut frame, line);
            frame.dbg.file_dirty = true;
        } else if self.line_map.is_none()
            && let Some(pkg_line) = package_line
        {
            // No imports: the reference resets the debug position to
            // the package statement at `$init` end (trailing
            // `debugline <package line>`; class scripts also re-dirty
            // the file so `debugfile` repeats, interface/function
            // scripts do not). MXML units (line-mapped) keep their
            // mapped trailing flush instead.
            self.dbg_set_line(&mut frame, pkg_line);
            if items.iter().any(|s| matches!(s, A::Stmt::Class(_))) {
                frame.dbg.file_dirty = true;
            }
        }

        let init = self.reserve_method();
        self.scripts[script_idx].init = init;
        // Script-init carries the same `""` leftover as cinit (the reference
        // names it likewise; dedups with the existing entry).
        self.record_method(init, Some(""), None, &[], 0, false);
        self.pool.intern_empty_residue();

        self.dbg_flush_final(&mut frame);
        if let Some(t) = cv_temp {
            frame.getlocal(t);
            frame.op0(OP_RETURNVALUE, -1);
            // The reference kills the completion-value temp at scope
            // exit (after the return).
            frame.asm.u8(OP_KILL);
            frame.asm.u30(t);
        } else {
            while frame.cur_depth > 0 {
                frame.op0(OP_POP, -1);
            }
            frame.op0(OP_RETURNVOID, 0);
        }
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
            A::Stmt::Interface(i) => {
                self.emit_script_interface(i, pkg_uri, script_idx, frame, slot_id)
            }
            A::Stmt::Function(f) => {
                self.emit_script_function(f, pkg_uri, script_idx, slot_id, frame)
            }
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

    /// Pre-intern chain links (name-first) plus the direct base so the
    /// self-`Multiname` interns in reference pool order; placeholder
    /// classes intern their self lookup first.
    fn preintern_chain(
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
            let (pkg, short) = split_dotted(link);
            chain_mns.push(self.pool.qname_name_first(pkg, short));
        }
        let base_mn = match &c.base {
            Some(t) => self.type_to_mn(t),
            None => self.qname_public("Object"),
        };
        (chain_mns, base_mn)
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
        // Placeholder (forward-referenced) classes publish in slot 0;
        // normally defined classes take the next script slot. A
        // placeholder never consumes a slot (its `var_index` was never
        // assigned: slot `0` is the "unresolved" marker). The slot is
        // allocated (and published for `is`-RHS slot loads) before the
        // class bodies are built.
        let placeholder = self.placeholders.contains(&qualify_pkg(pkg_uri, &c.name));
        // Generated CSS embed asset classes are forward-referenced, but the
        // reference publishes them with a plain QName self lookup: the
        // Multiname-over-package-set form would add a singleton ns-set and
        // a second multiname (probed: embed asset unit 417B vs 412B).
        let embed_css_asset = c.name.starts_with("_class_embed_css_");
        let slot = if placeholder {
            0
        } else {
            let slot = *slot_id;
            *slot_id += 1;
            slot
        };
        if !placeholder {
            self.script_slots.insert(c.name.clone(), slot);
        }
        let (ci, script_mn) = self.emit_class(c, pkg_uri)?;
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
        let (chain_mns, base_mn) =
            self.preintern_chain(c, pkg_uri, &links, placeholder, embed_css_asset);
        // Leading scope object for the final `initproperty`: placeholder
        // (forward-referenced) classes resolve it with a runtime
        // self-`Multiname` lookup over the package set (`findpropstrict`
        // with no `getproperty`/`pushscope` — its value waits on the
        // stack for the trailing `initproperty`); normally defined
        // classes read scope 0.
        if let Some(ns) = &c.name_span {
            self.dbg_set_line(frame, ns.line);
        }
        self.dbg_flush(frame);
        if placeholder {
            let pns = self.pool.package_ns(pkg_uri);
            let self_mn = if embed_css_asset {
                self.pool.qname(pns, &c.name)
            } else {
                let set = self.pool.ns_set(&[pns]);
                let name = self.pool.string(&c.name);
                self.pool
                    .multiname(Multiname::Multiname { name, ns_set: set })
            };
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
        // The doubled resolution re-evaluates the inheritance node
        // (`CodeGenerator.evaluate(ClassDefinitionNode)` baseclass at
        // :4363-4372): its position (the `extends` line) flushes with a
        // fresh `DebugFile` (re-origin at class evaluation entry,
        // :4322) before the second `findpropstrict`/`getproperty` pair.
        if let Some(base) = &c.base {
            self.dbg_set_line(frame, base.span.line);
            frame.dbg.file_dirty = true;
        }
        self.dbg_flush(frame);
        frame.op1(OP_FINDPROPSTRICT, base_mn, 1);
        frame.op1(OP_GETPROPERTY, base_mn, 0);
        frame.op1(OP_NEWCLASS, ci, 0);
        for _ in 0..=links.len() {
            frame.op0(OP_POPSCOPE, 0);
            frame.pop_scope_extra(1);
        }
        frame.op1(OP_INITPROPERTY, script_mn, -2);
        // Trailing position for identity-mapped (pure-AS3/TextFile)
        // units: the definition's attribute position (its first
        // metadata bracket, else the class keyword) is the last node
        // position evaluated in `$init`, flushing as a lone `DebugLine`
        // at the closing return (`ProgramNode` end,
        // `CodeGenerator.java:4055-4070`). Mapped (MXML) units keep the
        // last-import trailing flush in `emit_script`.
        if self.line_map.is_none() {
            let line = c.metadata.first().map_or(c.span.line, |m| m.span.line);
            self.dbg_set_line(frame, line);
        }
        Ok(())
    }

    /// Script-level interface: trait entry plus the find-and-publish dance.
    /// Script-level function: trait entry for the method.
    fn emit_script_function(
        &mut self,
        f: &A::FunctionDef,
        pkg_uri: &str,
        script_idx: usize,
        slot_id: &mut u32,
        frame: &mut Frame,
    ) -> Result<()> {
        // No `$init` ops for a script function, but the position sticks
        // (the next positioned item overrides it before flushing).
        self.dbg_set_line(frame, f.span.line);
        let func_name = f.name.clone().unwrap_or_default();
        // Top-level debug name is `Context.debugName("", name, [pkg])`:
        // `{pkg}:{name}` in a package, bare `{name}` in the default
        // package (the `ns:` slot of `qualify_debug` with no region).
        let dbg = qualify_debug("", Some(pkg_uri), &func_name, f.is_getter, f.is_setter);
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
}
