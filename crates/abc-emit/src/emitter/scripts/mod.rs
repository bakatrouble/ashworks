//! Script-level emission: packages, script traits and the script-init dance.

use super::frame::Frame;
use super::metadata::span_offset;
use super::namespaces::qualify_pkg;
use super::{ImportScope, Result, ScriptRec, TRAIT_CLASS, TraitRec};
use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::op::{
    OP_COERCE_A, OP_FINDPROPSTRICT, OP_GETPROPERTY, OP_GETSCOPEOBJECT, OP_INITPROPERTY, OP_KILL,
    OP_NEWCLASS, OP_POP, OP_POPSCOPE, OP_PUSHSCOPE, OP_RETURNVALUE, OP_RETURNVOID,
};
use ash_asc_parser::ast as A;
use std::collections::HashMap;

mod function;
mod items;

impl super::Emitter<'_> {
    #[expect(
        clippy::too_many_arguments,
        reason = "script emission context (package, items, imports, source) threads through every arm"
    )]
    pub(super) fn emit_script(
        &mut self,
        uri: &str,
        items: &[A::Stmt],
        explicit: HashMap<String, String>,
        bare_imports: std::collections::HashSet<String>,
        wildcard_packages: Vec<String>,
        last_import_line: Option<u32>,
        source_name: Option<String>,
        package_line: Option<u32>,
    ) -> Result<()> {
        self.imports = ImportScope {
            package: uri.to_string(),
            explicit,
            bare_imports,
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
            matches!(&s.kind, A::StmtKind::Expr(e) if !(self.omit_trace && super::statements::is_bare_trace_call(e)))
        });
        let cv_temp = if defines_cv { Some(frame.tmp()) } else { None };
        // Interfaces in a script that also carries slot-allocated
        // traits (classes, functions, vars, valued namespaces) take
        // allocated slots like every other script trait; a lone
        // slot-0 interface would auto-assign onto an explicit slot
        // index and corrupt the script vtable.
        self.script_iface_alloc = items.iter().any(|s| match &s.kind {
            A::StmtKind::Function(_) | A::StmtKind::Var(_) => true,
            A::StmtKind::Class(c) => !self.placeholders.contains(&qualify_pkg(uri, &c.name)),
            A::StmtKind::NamespaceDef { value, .. } => value.is_some(),
            _ => false,
        });
        // Placeholder class traits allocate sequentially too when the
        // script holds any allocated Slot/Const/Class trait: a lone
        // slot-0 placeholder auto-assigns vtable index 0, which the
        // first explicit slot id (1) then collides with.
        self.script_allocates = items.iter().any(|s| match &s.kind {
            A::StmtKind::Var(_) => true,
            A::StmtKind::Class(c) => !self.placeholders.contains(&qualify_pkg(uri, &c.name)),
            A::StmtKind::NamespaceDef { value, .. } => value.is_some(),
            _ => false,
        });
        Self::seed_script_var_types(&mut frame, items);
        let mut next_slot: u32 = 1;
        let mut deferred: Vec<&A::Expr> = Vec::new();
        for stmt in items {
            match &stmt.kind {
                A::StmtKind::Expr(e)
                    if self.omit_trace && super::statements::is_bare_trace_call(e) => {}
                A::StmtKind::Expr(e) => deferred.push(e),
                _ => self.emit_script_item(stmt, uri, script_idx, &mut frame, &mut next_slot)?,
            }
        }
        self.script_iface_alloc = false;
        self.script_allocates = false;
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
            items.iter().rev().find_map(|s| match &s.kind {
                A::StmtKind::Import(i) => Some(i.span.line),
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
            && !self.debug_file_verbatim
            && let Some(pkg_line) = package_line
        {
            // No imports: the reference resets the debug position to
            // the package statement at `$init` end (trailing
            // `debugline <package line>`; class scripts also re-dirty
            // the file so `debugfile` repeats, interface/function
            // scripts do not). MXML units (line-mapped) and verbatim
            // generated TextFile units (loader/factory sources, whose
            // `DebugFile` name stays bare) keep their pending
            // dance-trailing position instead: at `ProgramNode` end
            // the closing `Return` flushes the pending position as-is
            // (`CodeGenerator.java:4055-4067`).
            self.dbg_set_line(&mut frame, pkg_line);
            if items
                .iter()
                .any(|s| matches!(&s.kind, A::StmtKind::Class(_)))
            {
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
        // `FinishProgram`: every script trait's metadata mints now,
        // after the `$init` body (ActionBlockEmitter.java:2837).
        self.flush_pending_script_metadata();
        self.imports = ImportScope::default();
        Ok(())
    }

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
        match &stmt.kind {
            A::StmtKind::Class(c) => self.emit_script_class(c, pkg_uri, script_idx, frame, slot_id),
            A::StmtKind::Interface(i) => {
                self.emit_script_interface(i, pkg_uri, script_idx, frame, slot_id)
            }
            A::StmtKind::Function(f) => {
                self.emit_script_function(f, pkg_uri, script_idx, slot_id, frame)
            }
            A::StmtKind::Var(v) => self.emit_script_var(v, pkg_uri, script_idx, frame, slot_id),
            A::StmtKind::NamespaceDef {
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
            A::StmtKind::Import(_)
            | A::StmtKind::Include(_)
            | A::StmtKind::UseNamespace { .. }
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Placeholder(_)
            | A::StmtKind::Comment(_)
            | A::StmtKind::Error(_) => Ok(()),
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
        // Placeholder (forward-referenced) classes publish in slot 0;
        // normally defined classes take the next script slot. A
        // placeholder never consumes a slot (its `var_index` was never
        // assigned: slot `0` is the "unresolved" marker) — unless the
        // script also allocates slots for other traits, where the
        // auto-assigned index would collide (see `script_allocates`).
        // The slot is allocated (and published for `is`-RHS slot loads)
        // before the class bodies are built.
        let placeholder = self.placeholders.contains(&qualify_pkg(pkg_uri, &c.name));
        // Generated CSS embed asset classes are forward-referenced, but the
        // reference publishes them with a plain QName self lookup: the
        // Multiname-over-package-set form would add a singleton ns-set and
        // a second multiname to the pool. The driver marks such units via
        // `set_embed_css_asset` (creation-site kind), never by class name.
        let embed_css_asset = self.embed_css_asset;
        let slot = if placeholder && !self.script_allocates {
            0
        } else {
            let slot = *slot_id;
            *slot_id += 1;
            slot
        };
        if !placeholder {
            self.script_slots.insert(c.name, slot);
        }
        let (ci, script_mn) = self.emit_class(c, pkg_uri)?;
        let ctor_offset = super::metadata::ctor_name_offset(c);
        // Script-trait metadata mints at `FinishProgram` (after this
        // script's `$init` dance), not here — queue it for the flush.
        let trait_idx = self.scripts[script_idx].traits.len();
        self.defer_script_class_metadata(
            script_idx,
            trait_idx,
            &c.metadata,
            span_offset(c.name_span.as_ref()),
            ctor_offset,
        );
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
        let links: Vec<&str> = chain[..chain.len().saturating_sub(2)]
            .iter()
            .map(String::as_str)
            .collect();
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
        // Non-strict: the doubled re-evaluation leaves the base name
        // unresolved over the package definition's scope set
        // (`CodeGenerator.java:4390-4393` pushes
        // `node.pkgdef.used_namespaces` for the class evaluation);
        // the first resolution above keeps its resolved `QName`.
        let second_mn = if self.strict {
            base_mn
        } else {
            let segment = c.base.as_ref().and_then(A::TypeRef::last_segment);
            let short = match &c.base {
                Some(t) if t.is_star() => "*",
                _ => segment.map_or("Object", |s| s.as_str()),
            };
            self.package_scope_mn(pkg_uri, short)
        };
        frame.op1(OP_FINDPROPSTRICT, second_mn, 1);
        frame.op1(OP_GETPROPERTY, second_mn, 0);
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
}
