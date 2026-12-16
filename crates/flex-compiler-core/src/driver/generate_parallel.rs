//! batch1 `Generate` barrier (FLEX-1 slices 5–6): parallel
//! record + emission around a serial replay.
//!
//! Sub-step audit (serial `run_stage` order at `Generate`):
//!
//! | sub-step | reads | verdict |
//! | --- | --- | --- |
//! | record half (adapter prepare) | parsed program/text, unit snapshot (definitions, embed-class dedup base, source name) | **parallel** — collects deltas, mutates nothing (`adapters/asc/generate.rs`) |
//! | extra-context fill | others' `mxml.extra_*` context | replay (serial) |
//! | placeholders fill | others' referenced names / contexts / `[Embed]` rows | replay: record deltas (census, embeds) applied in source order make the snapshot exact — no text gates |
//! | external classes / ordinals | censuses | replay (records applied) |
//! | first-interface mark | earlier `Generate` bits + `i`/`s` deps | replay simulates the bit set; record deps (incl. skin `i`, pres `i`) already applied for earlier units |
//! | prelink tickets | defs/deps kinds + `generated_text` (deferred set) | replay on the calling thread at the serial point — deltas for earlier units applied, own deltas not yet; `thread_local!` catalog never moves |
//! | cache gate | filled unit + symbols (fingerprint excludes workflow) | replay: hit restores and skips prepare/emit; miss pends for store-after in the apply loop |
//! | record application | prepared deltas | replay, at the serial generate point |
//! | emission | filled unit + applied records + prepared tree | **parallel** (`generate_emit_batch`) |
//!
//! Admission: every pending unit's compiler must answer
//! `supports_generate_batch()` (Asc only today); `jobs<=1`,
//! singletons, duplicates and any hook returning `None` before
//! the replay starts take the exact serial `run_stage` sweep
//! untouched. Mixed sweeps (a pending unit whose compiler does
//! not support the split) stay serial — interleaving them with
//! the replay would break benchmark-mark order and needs its
//! own audit. `batch2` stays serial.

use std::collections::{HashMap, HashSet};

use super::cache_hook;
use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::adapters::asc_lower::PreparedGenerate;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

/// Replay outcomes aligned by pending position.
struct ReplayState {
    hits: Vec<bool>,
    pendings: Vec<Option<crate::cache_store::PendingUnit>>,
    prepare_errs: Vec<Option<CompileError>>,
    ready: Vec<Option<PreparedGenerate>>,
}

impl Driver<'_> {
    /// batch1 `Generate` sweep: record → replay → emit when
    /// admitted at `jobs > 1`, exact serial otherwise.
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
            self.stage_serial(Stage::Generate, &pending, sources, units, symbols, pre_link);
            return Ok(());
        }
        if self.generate_split_sweep(&pending, sources, units, symbols, pre_link, true)? {
            return Ok(());
        }
        self.stage_serial(Stage::Generate, &pending, sources, units, symbols, pre_link);
        Ok(())
    }

    /// Record→replay→emit sweep over an explicit pending list
    /// (batch1's whole Generate barrier, or one contiguous
    /// batch2 Generate run — slice 7). `Ok(false)` = not
    /// admitted / hook declined before any mutation: callers
    /// fall back to the exact serial sweep.
    pub(super) fn generate_split_sweep(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
        // `batch1` applies every item (cap checked between phases,
        // Java `:252-386`); `batch2` keeps the per-unit cap break (`:568`).
        phase_granular: bool,
    ) -> Result<bool, CompileError> {
        // Parallel replay maintains its own per-sweep table; drop
        // any serial-path cache/provenance first (a serial fallback
        // after this sweep recomputes from the post-replay units).
        self.external_classes_cache.invalidate();
        if !pending.iter().all(|&(si, _)| {
            self.compiler_for(&sources[si])
                .is_some_and(SubCompiler::supports_generate_batch)
        }) {
            return Ok(false);
        }
        // Record phase (parallel, read-only snapshots). A hook
        // returning `None` here has mutated nothing, so the
        // exact serial sweep is still available.
        let Some(mut prepareds) = self.generate_prepare_all(pending, sources, units, symbols)
        else {
            return Ok(false);
        };
        // Serial replay in source order (module audit).
        let mut state =
            self.generate_replay(pending, sources, units, symbols, pre_link, &mut prepareds);
        // Emit phase (parallel) over prepared, non-hit units.
        let mut emit_results =
            self.generate_emit_all(pending, sources, units, symbols, &mut state.ready);
        // Apply loop in source order: workflow bits, benchmark
        // marks, cache stores. Item failures wrap-record and mark
        // the unit errored, then the loop continues — identical to
        // the serial continuation in both batch shapes; only the
        // cap break differs (`phase_granular`, above).
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            if !phase_granular && self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            if state.hits[pos] {
                units[idx].workflow.set(Stage::Generate);
                self.mark_source(Stage::Generate, &sources[si].name);
                if !phase_granular {
                    self.resolve_expressions(units, symbols);
                }
                continue;
            }
            if let Some(e) = state.prepare_errs[pos].take() {
                self.wrap_error(e, Stage::Generate, &sources[si]);
                self.errored_units.insert(sources[si].name.clone());
                continue;
            }
            match emit_results[pos].take() {
                Some(Ok(())) => {
                    if let Some(p) = &state.pendings[pos] {
                        cache_hook::store_after(&mut self.cache, p, &units[idx]);
                    }
                    units[idx].workflow.set(Stage::Generate);
                    self.mark_source(Stage::Generate, &sources[si].name);
                    // Batch2 generate-arm `resolveExpression`
                    // (`:559`); batch1 resolves at site1/site2.
                    if !phase_granular {
                        self.resolve_expressions(units, symbols);
                    }
                }
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Generate, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => match self.run_stage(
                    Stage::Generate,
                    &sources[si],
                    units,
                    idx,
                    symbols,
                    pre_link,
                ) {
                    Ok(()) => {
                        if !phase_granular {
                            self.resolve_expressions(units, symbols);
                        }
                    }
                    Err(e) => {
                        self.record_unwrapped_error(e);
                        self.errored_units.insert(sources[si].name.clone());
                    }
                },
            }
        }
        Ok(true)
    }

    /// Record phase: prepare every pending unit grouped by
    /// compiler. `None` (a hook declined) → caller stays serial.
    fn generate_prepare_all(
        &self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &[CompilationUnit],
        symbols: &SymbolTable,
    ) -> Option<Vec<Option<Result<PreparedGenerate, CompileError>>>> {
        let mut prepareds: Vec<Option<Result<PreparedGenerate, CompileError>>> =
            pending.iter().map(|_| None).collect();
        // Slice 36: group first, prepare second. The in-tree
        // `generate_prepare_batch` hooks decline singleton groups
        // (Asc/Mxml `items.len() <= 1`), so a mixed sweep with a
        // singleton group can never be admitted — but preparing
        // the earlier groups first wasted that work on every
        // declined sweep (measured ~20s on an MXML-heavy shape:
        // Asc prepares discarded, then serial redo). Declining
        // here is observably identical (prepare mutates nothing;
        // the caller takes the exact serial sweep) minus waste.
        let mut groups: Vec<(&dyn SubCompiler, Vec<usize>)> = Vec::new();
        for &compiler in &self.compilers {
            let group: Vec<usize> = pending
                .iter()
                .enumerate()
                .filter_map(|(pos, &(si, _))| {
                    self.compiler_for(&sources[si])
                        .is_some_and(|c| same_compiler(c, compiler))
                        .then_some(pos)
                })
                .collect();
            if !group.is_empty() {
                groups.push((compiler, group));
            }
        }
        if groups.iter().any(|(_, group)| group.len() == 1) {
            return None;
        }
        for (compiler, group) in &groups {
            let group = group.clone();
            let items: Vec<(&Source, &CompilationUnit)> = group
                .iter()
                .map(|&pos| (&sources[pending[pos].0], &units[pending[pos].1]))
                .collect();
            let group_results =
                compiler.generate_prepare_batch(&items, symbols, self.config.jobs)?;
            debug_assert_eq!(group_results.len(), group.len());
            for (pos, result) in group.into_iter().zip(group_results) {
                prepareds[pos] = Some(result);
            }
        }
        Some(prepareds)
    }

    /// Serial replay in source order: fills + ticket + cache
    /// gate + record application at exactly the serial
    /// `run_stage` points (module audit). A prepare error records
    /// and replay continues with peers (phase completion, as the
    /// serial continuation); a missing prepared slot (contract
    /// breach) still stops the replay, leaving the rest to the
    /// apply-loop `run_stage` fallback.
    #[allow(
        clippy::too_many_arguments,
        reason = "driver sweep over the shared pending/symbols/pre-link state"
    )]
    fn generate_replay(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
        prepareds: &mut [Option<Result<PreparedGenerate, CompileError>>],
    ) -> ReplayState {
        let mut generated_before: Vec<bool> = units
            .iter()
            .map(|unit| unit.workflow.has(Stage::Generate))
            .collect();
        let mut state = ReplayState {
            hits: vec![false; pending.len()],
            pendings: (0..pending.len()).map(|_| None).collect(),
            prepare_errs: (0..pending.len()).map(|_| None).collect(),
            ready: (0..pending.len()).map(|_| None).collect(),
        };
        // Slice 13: merged external-classes table computed
        // once per sweep (was rebuilt from cloned census
        // rows at every unit — the dominant replay cost at
        // scale). Records/restores that actually change a
        // unit's census invalidate the cache; Asc records
        // rewrite identical censuses, so Asc sweeps never
        // invalidate after the first compute.
        let mut external_cache = std::sync::Arc::new(unit_setup::merged_external_classes(units));
        // Slice 14: incremental placeholder holders (refcount
        // index synced per unit as its records/restore land).
        let mut placeholder_index = crate::placeholders::PlaceholderIndex::build(units);
        for pos in 0..pending.len() {
            let (si, idx) = pending[pos];
            let census_before = units[idx].class_census.clone();
            crate::unit::fill_extra_unit_context(units, idx);
            if idx > 0 {
                units[idx].placeholders = placeholder_index.holders_for(units, idx);
            }
            units[idx].external_classes = std::sync::Arc::clone(&external_cache);
            crate::implements::fill_implements_entry_ordinals(units);
            crate::unit::mark_first_interface_dep(units, idx, &generated_before);
            self.report_ticket_known_defs(symbols, pre_link);
            pre_link.assign_file_private_tickets(units, idx, self.config.factor);
            match self.cache_gate(Stage::Generate, &sources[si], &mut units[idx], symbols) {
                Some(cache_hook::Gate::Hit) => {
                    state.hits[pos] = true;
                    generated_before[idx] = true;
                    if units[idx].class_census != census_before {
                        external_cache =
                            std::sync::Arc::new(unit_setup::merged_external_classes(units));
                    }
                    placeholder_index.sync_unit(idx, &units[idx]);
                    continue;
                }
                Some(cache_hook::Gate::Miss(p)) => state.pendings[pos] = Some(p),
                None => {}
            }
            match prepareds[pos].take() {
                Some(Ok(prepared)) => {
                    prepared.apply_records(&mut units[idx]);
                    if units[idx].class_census != census_before {
                        external_cache =
                            std::sync::Arc::new(unit_setup::merged_external_classes(units));
                    }
                    placeholder_index.sync_unit(idx, &units[idx]);
                    state.ready[pos] = Some(prepared);
                }
                Some(Err(e)) => {
                    // Phase completion: record the failure and keep
                    // replaying peers (the failed unit's records stay
                    // unapplied and its Generate bit unset, exactly
                    // as the serial continuation leaves it).
                    state.prepare_errs[pos] = Some(e);
                    continue;
                }
                None => break,
            }
            generated_before[idx] = true;
        }
        state
    }

    /// Emit phase: parallel `generate_emit_batch` per compiler
    /// group over prepared, non-hit units; results aligned by
    /// pending position. A declined batch falls back to serial
    /// per-unit emit (records/fills already replayed exactly).
    fn generate_emit_all(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        ready: &mut [Option<PreparedGenerate>],
    ) -> Vec<Option<Result<(), CompileError>>> {
        let mut emit_results: Vec<Option<Result<(), CompileError>>> =
            (0..pending.len()).map(|_| None).collect();
        let emit_positions: Vec<usize> = (0..pending.len())
            .filter(|&pos| ready[pos].is_some())
            .collect();
        let compilers: Vec<&dyn SubCompiler> = self.compilers.clone();
        for &compiler in &compilers {
            let group: Vec<usize> = emit_positions
                .iter()
                .copied()
                .filter(|&pos| {
                    self.compiler_for(&sources[pending[pos].0])
                        .is_some_and(|c| same_compiler(c, compiler))
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            let by_unit: HashMap<usize, usize> = group
                .iter()
                .enumerate()
                .map(|(slot, &pos)| (pending[pos].1, slot))
                .collect();
            let mut staged: Vec<(usize, &Source, &mut CompilationUnit)> =
                Vec::with_capacity(group.len());
            for (ui, unit) in units.iter_mut().enumerate() {
                if let Some(&slot) = by_unit.get(&ui) {
                    staged.push((slot, &sources[pending[group[slot]].0], unit));
                }
            }
            staged.sort_unstable_by_key(|(slot, _, _)| *slot);
            let mut items: Vec<(&Source, &mut CompilationUnit)> =
                staged.into_iter().map(|(_, s, u)| (s, u)).collect();
            let mut subset: Vec<Option<PreparedGenerate>> =
                group.iter().map(|&pos| ready[pos].take()).collect();
            match compiler.generate_emit_batch(&mut items, &mut subset, symbols, self.config.jobs) {
                Some(group_results) => {
                    debug_assert_eq!(group_results.len(), group.len());
                    for (pos, result) in group.iter().zip(group_results) {
                        emit_results[*pos] = Some(result);
                    }
                }
                None => {
                    for (slot, ((source, unit), prepared)) in
                        items.iter_mut().zip(subset.iter_mut()).enumerate()
                    {
                        let result = match prepared.take() {
                            Some(prepared) => {
                                compiler.generate_emit(source, unit, prepared, symbols)
                            }
                            None => Err(CompileError::SubCompilerFailed {
                                stage: Stage::Generate,
                                source: source.name.clone(),
                                message: "missing prepared generate".to_string(),
                                kind: crate::SubCompilerFailureKind::Other,
                            }),
                        };
                        emit_results[group[slot]] = Some(result);
                    }
                }
            }
        }
        emit_results
    }
}
