//! batch1 `Generate` barrier (FLEX-1 slice 5): admitted
//! parallel emission after a serial fill replay.
//!
//! Sub-step audit (serial `run_stage` order at `Generate`):
//!
//! | sub-step | reads | parallel verdict |
//! | --- | --- | --- |
//! | fill extra context (`unit.rs`) | other units' `mxml.extra_*` context keys | Asc generate never writes those keys; pending non-Asc excluded by admission — replay-exact |
//! | fill placeholders (`placeholders.rs`) | others' referenced names / contexts / `[Embed]` rows | embeds recorded only at generate (`asc_lower/records.rs`): admission requires none (text gate + empty rows). Referenced names: parse1 census vs generate census differ only via trace-strip (`"trace"` short name) — admission excludes it |
//! | fill external classes | every unit's class census | stable (same expanded program at parse1 and generate — `parse_asc_with` is `parse_asc_with_expanded`) |
//! | implements ordinals | implements/defined censuses | stable; idempotent |
//! | first-interface mark (`unit.rs`) | earlier units' `Generate` bits + `i`/`s` deps | replay simulates the bit set exactly (`generated_before`); Asc generate's only added kinded dep is the `IEventDispatcher` bindable edge — admission excludes a pending unit defining that interface |
//! | prelink tickets (`prelink/tickets/`) | dep snapshot growing during the sweep | admission requires a ticket-inert pre-link (`assigns_file_private_tickets() == false`); replay still calls it (no-op) for fidelity. Ticket assignment stays on this calling thread — the `thread_local!` catalog never moves |
//! | persistent-cache gate (`cache_hook.rs`) | cache + filled unit | admission requires no open cache; cached compiles stay serial |
//! | emission (adapter `generate`) | filled unit fields + symbol snapshot | parallel via `generate_batch` (Asc only today: ignores symbols, reads filled fields) |
//!
//! Record sub-steps inside Asc generate (extension passes,
//! embed/bindable/watcher/managed recording, generate census)
//! are unit-local and fill-independent — see
//! `adapters/asc/generate.rs`. Under admission the recorded
//! embeds stay empty, so a later unit's replayed fills see the
//! same sibling state the serial sweep would see at its turn.
//! Any admission failure takes the exact serial `run_stage`
//! path untouched (no replay has run yet). `batch2` stays serial.

use std::collections::{HashMap, HashSet};

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

impl Driver<'_> {
    /// batch1 `Generate` sweep: admitted parallel emission when
    /// `jobs > 1`, exact serial `run_stage` otherwise.
    pub(super) fn batch1_generate(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let mut pending: Vec<(usize, usize)> = Vec::new();
        for (si, s) in sources.iter().enumerate() {
            let idx = unit_setup::unit_idx(units, &s.name);
            if !units[idx].workflow.has(Stage::Generate) {
                pending.push((si, idx));
            }
        }
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if self.config.jobs <= 1 || pending.len() <= 1 || duplicate {
            return self.stage_serial(Stage::Generate, &pending, sources, units, symbols, pre_link);
        }
        let Some(compiler) = self.generate_admission(&pending, sources, units, pre_link) else {
            return self.stage_serial(Stage::Generate, &pending, sources, units, symbols, pre_link);
        };
        // Serial fill replay in source order (module doc): every
        // fill `run_stage` would apply at this unit's turn, with
        // earlier pending units counted as generated for the
        // first-interface mark. Workflow bits stay untouched
        // until the apply loop below.
        let mut generated_before: Vec<bool> = units
            .iter()
            .map(|unit| unit.workflow.has(Stage::Generate))
            .collect();
        for &(_, idx) in &pending {
            crate::unit::fill_extra_unit_context(units, idx);
            unit_setup::fill_placeholders(units, idx);
            unit_setup::fill_external_classes(units, idx);
            crate::implements::fill_implements_entry_ordinals(units);
            crate::unit::mark_first_interface_dep(units, idx, &generated_before);
            pre_link.assign_file_private_tickets(units, idx, self.config.factor);
            generated_before[idx] = true;
        }
        let by_unit: HashMap<usize, usize> = pending
            .iter()
            .enumerate()
            .map(|(pos, &(_, idx))| (idx, pos))
            .collect();
        let mut staged: Vec<(usize, &Source, &mut CompilationUnit)> =
            Vec::with_capacity(pending.len());
        for (ui, unit) in units.iter_mut().enumerate() {
            if let Some(&pos) = by_unit.get(&ui) {
                staged.push((pos, &sources[pending[pos].0], unit));
            }
        }
        staged.sort_unstable_by_key(|(pos, _, _)| *pos);
        let positions: Vec<usize> = staged.iter().map(|(pos, _, _)| *pos).collect();
        let mut items: Vec<(&Source, &mut CompilationUnit)> =
            staged.into_iter().map(|(_, s, u)| (s, u)).collect();
        let Some(group_results) = compiler.generate_batch(&mut items, symbols, self.config.jobs)
        else {
            // supports_generate_batch() promised Some; if a
            // compiler breaks that contract, the replayed fills
            // are idempotent under admission and the exact
            // serial sweep recomputes them per unit.
            return self.stage_serial(Stage::Generate, &pending, sources, units, symbols, pre_link);
        };
        debug_assert_eq!(group_results.len(), positions.len());
        let mut results: Vec<Option<Result<(), CompileError>>> =
            positions.iter().map(|_| None).collect();
        for (pos, result) in positions.iter().zip(group_results) {
            results[*pos] = Some(result);
        }
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            if self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            match results[pos].take() {
                Some(Ok(())) => {
                    units[idx].workflow.set(Stage::Generate);
                    self.mark_source(Stage::Generate, &sources[si].name);
                }
                Some(Err(e)) => return Err(self.wrap_error(e, Stage::Generate, &sources[si])),
                None => {
                    self.run_stage(Stage::Generate, &sources[si], units, idx, symbols, pre_link)?;
                }
            }
        }
        Ok(())
    }

    /// Admission for parallel emission (module doc): one
    /// `supports_generate_batch` compiler for every pending
    /// unit, no open cache, ticket-inert pre-link, and pending
    /// sources/units clear of the embed/include/trace/
    /// `IEventDispatcher` divergences. `None` → exact serial.
    fn generate_admission<'b>(
        &self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &[CompilationUnit],
        pre_link: &dyn PreLink,
    ) -> Option<&'b dyn SubCompiler>
    where
        Self: 'b,
    {
        if self.cache.is_some() || pre_link.assigns_file_private_tickets() {
            return None;
        }
        let compiler = self.compiler_for(&sources[pending[0].0])?;
        if !compiler.supports_generate_batch() {
            return None;
        }
        for &(si, idx) in pending {
            let unit = &units[idx];
            let same = self
                .compiler_for(&sources[si])
                .is_some_and(|c| same_compiler(c, compiler));
            let text_ok = sources[si]
                .load_text()
                .is_ok_and(|text| !text.contains("Embed") && !text.contains("include"));
            let trace_named = unit
                .defined_classes
                .iter()
                .any(|(_, short)| short == "trace");
            let defines_iedispatcher = unit.class_census.iter().any(|row| {
                row.interface && row.dotted.replace(':', ".") == "flash.events.IEventDispatcher"
            });
            if !same
                || !text_ok
                || trace_named
                || defines_iedispatcher
                || !unit.embeds.is_empty()
                || !unit.embed_classes.is_empty()
            {
                return None;
            }
        }
        Some(compiler)
    }
}
