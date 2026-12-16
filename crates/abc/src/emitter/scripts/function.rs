//! Script-level function trait emission (split from `scripts`).

use asc_frontend::ast as A;

use super::super::frame::Frame;
use super::super::functions::qualify_debug;
use super::super::metadata::span_offset;
use super::super::{Result, TRAIT_FUNCTION, TraitRec};

impl super::super::Emitter<'_> {
    /// Script-level interface: trait entry plus the find-and-publish dance.
    /// Script-level function: trait entry for the method.
    pub(super) fn emit_script_function(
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
        let trait_idx = self.scripts[script_idx].traits.len();
        self.defer_member_metadata(
            script_idx,
            trait_idx,
            &f.metadata,
            span_offset(f.name_span.as_ref()),
        );
        self.scripts[script_idx].traits.push(TraitRec {
            name_idx: name,
            kind: TRAIT_FUNCTION,
            method_flags: 0,
            data1: *slot_id,
            data2: mi,
            vindex: 0,
            vkind: 0,
            metadata: None,
        });
        *slot_id += 1;
        Ok(())
    }
}
