//! batch1 `Generate` barrier (slices 5–6): parallel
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
//! | file-private rank | unit source names snapshot | replay: pure sorted-name rank lookup (driver-owned; no catalog, no cross-unit state) |
//! | cache gate | filled unit + symbols (fingerprint excludes workflow) | replay: hit restores and skips prepare/emit; miss pends for store-after in the apply loop |
//! | record application | prepared deltas | replay, at the serial generate point |
//! | emission | filled unit + applied records + prepared tree | **parallel** (`generate_emit_batch`) |
//!
//! Admission: every pending unit's compiler must answer
//! `supports_generate_batch()` (Asc only today); duplicates
//! take the pool `run_stage` loop. Mixed sweeps (a pending
//! unit whose compiler does not support the split) execute
//! their per-item `run_stage` loop on the resolved pool —
//! interleaving them with the replay would break
//! benchmark-mark order and needs its own audit. Execution
//! is on the resolved pool at every `jobs`.

use std::collections::{HashMap, HashSet};

use super::cache_hook;
use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};
use ash_resolve::prepared::PreparedGenerate;

/// Replay outcomes aligned by pending position.
struct ReplayState {
    hits: Vec<bool>,
    pendings: Vec<Option<crate::cache_store::PendingUnit>>,
    prepare_errs: Vec<Option<CompileError>>,
    ready: Vec<Option<PreparedGenerate>>,
}

impl Driver<'_> {
    /// batch1 `Generate` sweep: record → replay → emit on
    /// the resolved pool at every `jobs` (declined split:
    /// pool loop).
    pub(super) fn batch1_generate(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let pending = unit_setup::pending_units(sources, units, Stage::Generate);
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if duplicate {
            self.stage_pool_loop(Stage::Generate, &pending, sources, units, symbols, pre_link);
            return Ok(());
        }
        if self.generate_split_sweep(&pending, sources, units, symbols, true)? {
            return Ok(());
        }
        self.stage_pool_loop(Stage::Generate, &pending, sources, units, symbols, pre_link);
        Ok(())
    }

    /// Record→replay→emit sweep over an explicit pending list
    /// (batch1 barrier, or one batch2 Generate run —).
    /// `Ok(false)` = declined pre-mutation; callers go serial.
    pub(super) fn generate_split_sweep(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        // `batch1` applies every item (cap checked between phases,
        // Java `:252-386`); `batch2` keeps the per-unit cap break (`:568`).
        phase_granular: bool,
    ) -> Result<bool, CompileError> {
        // Parallel replay maintains its own per-sweep table; drop
        // any pool-loop cache/provenance first (a pool-loop fallback
        // after this sweep recomputes from the post-replay units).
        self.external_classes_cache.invalidate();
        if !pending.iter().all(|&(si, _)| {
            self.compiler_for(&sources[si])
                .is_some_and(SubCompiler::supports_generate_batch)
        }) {
            return Ok(false);
        }
        // Record phase (on the resolved pool, read-only snapshots).
        let mut prepareds = self.generate_prepare_all(pending, sources, units, symbols);
        // Serial replay in source order (module audit).
        let mut state = self.generate_replay(pending, sources, units, symbols, &mut prepareds);
        // Emit phase (parallel) over prepared, non-hit units.
        let mut emit_results =
            self.generate_emit_all(pending, sources, units, symbols, &mut state.ready);
        // Apply loop in source order: workflow bits, benchmark
        // marks, cache stores. Item failures wrap-record and mark
        // the unit errored, then the loop continues — identical to
        // the serial continuation in both batch shapes; only the
        // cap break differs (`phase_granular`, above). Bookkeeping
        // only: all seam work already executed on pools above.
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            if !phase_granular && self.failed() {
                return Err(unit_setup::too_many_errors(&self.errors));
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
                None => {
                    let message = "internal: missing emit result".to_string();
                    let e = CompileError::SubCompilerFailed {
                        stage: Stage::Generate,
                        source: sources[si].name.clone(),
                        records: vec![ash_resolve::config::subcompiler_failure_record(
                            Stage::Generate,
                            &sources[si].name,
                            &message,
                        )],
                        message,
                        kind: crate::SubCompilerFailureKind::Other,
                    };
                    self.wrap_error(e, Stage::Generate, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        }
        Ok(true)
    }

    /// Record phase: prepare every pending unit grouped by
    /// compiler on the resolved pool (hook, else per-item
    /// `generate_prepare_one` via `par_iter`).
    fn generate_prepare_all(
        &self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &[CompilationUnit],
        symbols: &SymbolTable,
    ) -> Vec<Option<Result<PreparedGenerate, CompileError>>> {
        let mut prepareds: Vec<Option<Result<PreparedGenerate, CompileError>>> =
            pending.iter().map(|_| None).collect();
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
        for (compiler, group) in &groups {
            let group = group.clone();
            let items: Vec<(&Source, &CompilationUnit)> = group
                .iter()
                .map(|&pos| (&sources[pending[pos].0], &units[pending[pos].1]))
                .collect();
            let group_results = if let Some(group_results) =
                compiler.generate_prepare_batch(&items, symbols, self.config.jobs)
            {
                group_results
            } else {
                use rayon::prelude::*;
                let pool = crate::pool::resolve_pool(self.config.jobs, group.len());
                pool.install(|| {
                    items
                        .par_iter()
                        .map(|item| compiler.generate_prepare_one(item.0, item.1, symbols))
                        .collect()
                })
            };
            debug_assert_eq!(group_results.len(), group.len());
            for (pos, result) in group.into_iter().zip(group_results) {
                prepareds[pos] = Some(result);
            }
        }
        prepareds
    }

    /// Serial replay in source order: fills, file-private rank,
    /// cache gate and record application at exactly the serial
    /// `run_stage` points (module audit). Prepare errors record
    /// and replay continues (phase completion); a missing prepared
    /// slot (contract breach) stops replay to the apply-loop
    /// fallback.
    fn generate_replay(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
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
        // Slice 13: merged external-classes table computed once
        // per sweep (was rebuilt per unit — dominant replay cost).
        // Census-changing records/restores invalidate it; Asc
        // records rewrite identical censuses, so Asc sweeps never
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
                units[idx].deps.placeholders = placeholder_index.holders_for(units, idx);
            }
            units[idx].external_classes = std::sync::Arc::clone(&external_cache);
            crate::implements::fill_implements_entry_ordinals(units);
            crate::unit::mark_first_interface_dep(units, idx, &generated_before);
            self.assign_file_private_rank(units, idx);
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

    /// Emit phase: `generate_emit_batch` per compiler group
    /// over prepared, non-hit units on the resolved pool;
    /// results aligned by pending position. A declined batch
    /// falls back to per-unit emit on the resolved pool
    /// (records/fills already replayed exactly).
    #[expect(
        clippy::single_match_else,
        reason = "per-compiler emit groups: hook-or-pool declined-batch execution"
    )]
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
                    // declined-batch emit for this group
                    // on the resolved pool (once per group).
                    let pool = crate::pool::resolve_pool(self.config.jobs, group.len());
                    pool.install(|| {
                        for (slot, ((source, unit), prepared)) in
                            items.iter_mut().zip(subset.iter_mut()).enumerate()
                        {
                            let result = match prepared.take() {
                                Some(prepared) => {
                                    compiler.generate_emit(source, unit, prepared, symbols)
                                }
                                None => {
                                    let message = "missing prepared generate".to_string();
                                    Err(CompileError::SubCompilerFailed {
                                        stage: Stage::Generate,
                                        source: source.name.clone(),
                                        records: vec![
                                            ash_resolve::config::subcompiler_failure_record(
                                                Stage::Generate,
                                                &source.name,
                                                &message,
                                            ),
                                        ],
                                        message,
                                        kind: crate::SubCompilerFailureKind::Other,
                                    })
                                }
                            };
                            emit_results[group[slot]] = Some(result);
                        }
                    });
                }
            }
        }
        emit_results
    }
}
