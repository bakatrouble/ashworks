//! batch2 same-stage run parallelism (FLEX-1 slice 7).
//!
//! Audit (batch2 executes targets in source order, one stage
//! per visit, `driver/next_source.rs`; `resolveInheritance`
//! runs after every `Parse1`, `resolveNamespace` after every
//! `Analyze1`, `resolveType`/`resolveExpression` after every
//! `Analyze2` — `driver/mod.rs` `batch2`):
//!
//! * `Preprocess` — pure per source (slice-3a audit: no symbol
//!   table, no unit). Safe to group anywhere in the target list.
//! * `Parse1` — **serial, or two-phase rung (b) below**
//!   (slice-2 hazard): the
//!   interleaved `resolveInheritance` registers definitions
//!   (`driver/resolve.rs`) that later `parse1`s read through
//!   the catalog, and MultiName promotion outcomes depend on
//!   which definitions exist at promotion time. A grouped
//!   snapshot changes both (proven by the schedule test in
//!   `tests/unit/jobs_batch2_parse1.rs`). Slice 10 proved
//!   `parse1` itself reads sibling registrations (dependency
//!   census against the catalog), so deferred promotion
//!   alone is also unsafe. Slice 11 shipped rung (b)
//!   (catalog-free FXG/i18n/SWC prepare whole-parse1);
//!   slice 12 rung (a) admits Asc/MXML/CSS via driver-
//!   carried payloads (prepare = catalog-free parse,
//!   payload = Program/Document/sheet, tail = catalog
//!   reads at replay — slice-12 section of
//!   `docs/workflow/parallelize.md`). Replay is serial
//!   for all: tail, bit/mark, prefix-scoped
//!   `resolveInheritance` (below).
//! * `Parse2` / `Postprocess` — pure per unit, no resolver
//!   interleave. Safe to group.
//! * `Analyze1..4` — reads the definitions snapshot (catalog
//!   reads `definitions` only — `resolve/mod.rs`
//!   `SymbolCatalog`; the MultiName cache is never read by
//!   analyze). Inside a *contiguous* run of one analyze stage
//!   no `Parse1` intervenes, so definitions cannot change
//!   (the resolve calls between serial turns only touch the
//!   MultiName cache + own-unit lists); grouping is exact when
//!   the apply loop replays those resolve calls per unit.
//!   Non-contiguous grouping would miss definitions registered
//!   by interleaved `Parse1`s — hence runs, not whole batches.
//! * `Generate` — contiguous runs reuse the slice-6 sweep:
//!   inside a run no other stage executes, so replay state
//!   (records applied in run order, tickets, cache gates)
//!   matches serial exactly; units outside the run are frozen
//!   during the run in both schedules. Mixed/non-supporting
//!   runs stay serial (benchmark-mark order).
//!
//! Slice-10 audit (non-contiguous grouping): unreachable in
//! waves `select_targets` produces. Within one `batch` call
//! over a fixed source list, per-unit next-stage rank is
//! nondecreasing in source order at every wave start: free
//! passes select whole stage blocks, budgeted passes select
//! a suffix of one stage block (reverse scan, budget stop),
//! and visiting advances each selected unit by one stage —
//! suffix/whole-block advancement preserves the invariant.
//! Units appended between batches (PreLink/extra sources)
//! start fresh at the tail while predecessors are complete
//! (`next_pending == None`), and evicted-recreated units are
//! alone pending, so seams create no same-stage separation
//! either. A temporary wave probe over the full suites plus
//! budget-starved fixtures (880 tests) observed zero
//! non-contiguous or non-monotonic waves; the starvation
//! fixtures are pinned as identity tests in
//! `tests/unit/jobs_batch2_waves.rs`. Contiguous runs are
//! therefore maximal for every reachable wave, and a
//! wave-wide grouping extension would be dead code — not
//! shipped. (Snapshot semantics, recorded for any future
//! invariant break: analyze reads the definitions-only
//! catalog (`SymbolCatalog` never reads the MultiName
//! cache), so grouping across a `Parse1` would miss its
//! registrations; grouping across `Analyze1`/`Analyze2`
//! interleaves crosses driver resolves that drain every
//! unit's pending MultiNames between serial turns — not
//! proven equivalent, excluded; `Generate` replay reads
//! other units (fills/tickets/first-interface), so grouped
//! generates must stay contiguous. Pure per-unit stages
//! (`Preprocess`/`Parse2`/`Postprocess`) would be safe to
//! group anywhere, but the pattern does not occur.)
//!
//! `batch2_run` returns `Ok(false)` only before any mutation
//! (admission/hook decline); callers then take the exact
//! serial single-step path.

use std::collections::{HashMap, HashSet};

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

fn pass_of(stage: Stage) -> u8 {
    match stage {
        Stage::Analyze1 => 1,
        Stage::Analyze2 => 2,
        Stage::Analyze3 => 3,
        _ => 4,
    }
}

impl Driver<'_> {
    /// Execute one contiguous same-stage batch2 run via the
    /// batch1 hooks. `Ok(false)` = not handled (caller serial).
    pub(super) fn batch2_run(
        &mut self,
        stage: Stage,
        run: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<bool, CompileError> {
        self.external_classes_cache.invalidate();
        let mut seen = HashSet::new();
        if run.iter().any(|&(_, idx)| !seen.insert(idx)) {
            return Ok(false);
        }
        match stage {
            Stage::Generate => {
                self.generate_split_sweep(run, sources, units, symbols, pre_link, false)
            }
            Stage::Preprocess
            | Stage::Parse2
            | Stage::Analyze1
            | Stage::Analyze2
            | Stage::Analyze3
            | Stage::Analyze4
            | Stage::Postprocess => {
                self.batch2_stage_run(stage, run, sources, units, symbols, pre_link)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// batch2 two-phase `Parse1` block (slice 11): phase A
    /// runs catalog-free parse1 halves in parallel for
    /// `supports_parse1_two_phase` compilers; phase B
    /// replays in target order (tail, workflow bit, mark,
    /// prefix-scoped `resolveInheritance` with the
    /// committed set = units whose `Parse1` bit is set).
    /// Unsupported or declined positions take the serial
    /// `run_stage` at their turn (with the same scoped
    /// resolve, so phase-A definitions of later units
    /// never register early). `Ok(false)` = not admitted
    /// (before any mutation); caller takes the serial path.
    pub(super) fn batch2_parse1_two_phase(
        &mut self,
        block: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<bool, CompileError> {
        self.external_classes_cache.invalidate();
        let mut seen = HashSet::new();
        if block.iter().any(|&(_, idx)| !seen.insert(idx)) {
            return Ok(false);
        }
        let eligible: Vec<bool> = block
            .iter()
            .map(|&(si, _)| {
                self.compiler_for(&sources[si])
                    .is_some_and(SubCompiler::supports_parse1_two_phase)
            })
            .collect();
        if eligible.iter().filter(|&&e| e).count() < 2 {
            return Ok(false);
        }
        // Phase A (parallel, catalog-free): prepare per
        // compiler group. A declined group leaves its
        // positions `None` — replay falls back to serial
        // `run_stage` for them (hook contract: `None` did
        // not mutate).
        let mut results: Vec<Option<crate::api::Parse1Prepared>> =
            block.iter().map(|_| None).collect();
        let compilers: Vec<&dyn SubCompiler> = self.compilers.clone();
        for &compiler in &compilers {
            let group: Vec<usize> = block
                .iter()
                .enumerate()
                .filter_map(|(pos, &(si, _))| {
                    (eligible[pos]
                        && self
                            .compiler_for(&sources[si])
                            .is_some_and(|c| same_compiler(c, compiler)))
                    .then_some(pos)
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            let by_unit: HashMap<usize, usize> = group
                .iter()
                .enumerate()
                .map(|(slot, &pos)| (block[pos].1, slot))
                .collect();
            let mut staged: Vec<(usize, &Source, &mut CompilationUnit)> =
                Vec::with_capacity(group.len());
            for (ui, unit) in units.iter_mut().enumerate() {
                if let Some(&slot) = by_unit.get(&ui) {
                    staged.push((slot, &sources[block[group[slot]].0], unit));
                }
            }
            staged.sort_unstable_by_key(|(slot, _, _)| *slot);
            let mut items: Vec<(&Source, &mut CompilationUnit)> =
                staged.into_iter().map(|(_, s, u)| (s, u)).collect();
            if let Some(group_results) =
                compiler.parse1_prepare_batch(&mut items, symbols, self.config.jobs)
            {
                debug_assert_eq!(group_results.len(), group.len());
                for (pos, result) in group.into_iter().zip(group_results) {
                    results[pos] = Some(result);
                }
            }
        }
        // Phase B (serial replay in target order). Item failures
        // record and stall only their unit (batch2 continuation,
        // `CompilerAPI.java:445-595`): the scoped resolve after a
        // failed unit would be a no-op anyway (committed = Parse1
        // bit set), so it is skipped exactly as serially.
        for (pos, &(si, idx)) in block.iter().enumerate() {
            if self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            let failed = match results[pos].take() {
                Some(Ok(payload)) => match self.compiler_for(&sources[si]) {
                    None => {
                        self.errors.push(CompileError::NoCompilerForMime {
                            source: sources[si].name.clone(),
                            mime: sources[si].mime.clone(),
                        });
                        true
                    }
                    Some(compiler) => {
                        match compiler
                            .parse1_tail(&sources[si], &mut units[idx], symbols, payload)
                            .map_err(|e| self.wrap_error(e, Stage::Parse1, &sources[si]))
                        {
                            Ok(()) => {
                                units[idx].workflow.set(Stage::Parse1);
                                self.mark_source(Stage::Parse1, &sources[si].name);
                                false
                            }
                            Err(_) => true,
                        }
                    }
                },
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Parse1, &sources[si]);
                    true
                }
                None => {
                    match self.run_stage(Stage::Parse1, &sources[si], units, idx, symbols, pre_link)
                    {
                        Ok(()) => false,
                        Err(e) => {
                            self.record_unwrapped_error(e);
                            true
                        }
                    }
                }
            };
            if failed {
                self.errored_units.insert(sources[si].name.clone());
                continue;
            }
            self.resolve_inheritance_scoped(units, symbols, &|unit: &CompilationUnit| {
                unit.workflow.has(Stage::Parse1)
            });
        }
        Ok(true)
    }

    /// Hook compute + in-order apply for the non-Generate run
    /// stages (module audit). Positions whose compiler has no
    /// hook take `run_stage` inside the apply loop, exactly as
    /// `stage_parallel` does for batch1.
    fn batch2_stage_run(
        &mut self,
        stage: Stage,
        run: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let mut results: Vec<Option<Result<(), CompileError>>> = run.iter().map(|_| None).collect();
        let compilers: Vec<&dyn SubCompiler> = self.compilers.clone();
        for &compiler in &compilers {
            let group: Vec<usize> = run
                .iter()
                .enumerate()
                .filter_map(|(pos, &(si, _))| {
                    self.compiler_for(&sources[si])
                        .is_some_and(|c| same_compiler(c, compiler))
                        .then_some(pos)
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            let group_results = if stage == Stage::Preprocess {
                let refs: Vec<&Source> = group.iter().map(|&pos| &sources[run[pos].0]).collect();
                compiler.preprocess_batch(&refs, self.config.jobs)
            } else {
                let by_unit: HashMap<usize, usize> = group
                    .iter()
                    .enumerate()
                    .map(|(slot, &pos)| (run[pos].1, slot))
                    .collect();
                let mut staged: Vec<(usize, &Source, &mut CompilationUnit)> =
                    Vec::with_capacity(group.len());
                for (ui, unit) in units.iter_mut().enumerate() {
                    if let Some(&slot) = by_unit.get(&ui) {
                        staged.push((slot, &sources[run[group[slot]].0], unit));
                    }
                }
                staged.sort_unstable_by_key(|(slot, _, _)| *slot);
                let mut items: Vec<(&Source, &mut CompilationUnit)> =
                    staged.into_iter().map(|(_, s, u)| (s, u)).collect();
                match stage {
                    Stage::Parse2 => compiler.parse2_batch(&mut items, self.config.jobs),
                    Stage::Analyze1 | Stage::Analyze2 | Stage::Analyze3 | Stage::Analyze4 => {
                        compiler.analyze_batch(
                            &mut items,
                            pass_of(stage),
                            symbols,
                            self.config.jobs,
                        )
                    }
                    Stage::Postprocess => compiler.postprocess_batch(&mut items, self.config.jobs),
                    _ => None,
                }
            };
            if let Some(group_results) = group_results {
                debug_assert_eq!(group_results.len(), group.len());
                for (pos, result) in group.into_iter().zip(group_results) {
                    results[pos] = Some(result);
                }
            }
        }
        // Apply in run order with batch2 continuation: item
        // failures record and stall only their unit (the cap
        // break above stays per-unit, as in `batch2` serial);
        // the resolve interleave runs only after successes.
        for (pos, &(si, idx)) in run.iter().enumerate() {
            if self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            let failed = match results[pos].take() {
                Some(Ok(())) => {
                    units[idx].workflow.set(stage);
                    self.mark_source(stage, &sources[si].name);
                    false
                }
                Some(Err(e)) => {
                    self.wrap_error(e, stage, &sources[si]);
                    true
                }
                None => match self.run_stage(stage, &sources[si], units, idx, symbols, pre_link) {
                    Ok(()) => false,
                    Err(e) => {
                        self.record_unwrapped_error(e);
                        true
                    }
                },
            };
            if failed {
                self.errored_units.insert(sources[si].name.clone());
                continue;
            }
            match stage {
                Stage::Analyze1 => self.resolve_namespace(units, symbols),
                Stage::Analyze2 => {
                    self.resolve_type(units, symbols);
                    self.resolve_expressions(units, symbols);
                }
                _ => {}
            }
        }
        Ok(())
    }
}
