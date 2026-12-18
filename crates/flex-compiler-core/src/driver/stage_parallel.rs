//! batch1 barrier parallelism for the per-unit semantics stages
//! (FLEX-1 slice 4): `Parse2`, `Analyze1..4`, `Postprocess`.
//!
//! Purity audit (the slice-2/3a argument, per stage): at each
//! batch1 barrier every pending unit has finished the previous
//! stage, and the driver resolve phases between barriers
//! (`resolveInheritance` after `Parse1`, `resolveNamespace` after
//! `Analyze1`, `resolveType`/`resolveExpression` after `Analyze2`)
//! have already run serially on the calling thread — they own the
//! `SymbolTable` MultiName cache and stay serial. During a stage
//! sweep the symbol table is therefore a read-only snapshot:
//!
//! * `Parse2`/`Postprocess` take no symbol table at all
//!   (`AscAdapter` impls are a fresh-parser validation / a
//!   unit-local bytes check).
//! * `Analyze1..4` (`AscAdapter::analyze` is the only implementor;
//!   MXML/CSS/FXG/SWC analyze are no-ops and i18n's pass-1 harvest
//!   is not hooked, so those compilers execute the per-item
//!   `run_stage` loop on the sweep pool)
//!   reads the snapshot plus the now-`Sync` `AbcCache` and
//!   `SourcePath` memo caches — every answer is a pure function
//!   of the snapshot/bytes, duplicate parses are discarded
//!   first-insert-wins (slice-2 policy) — and writes only its own
//!   unit. See `adapters/asc/analyze.rs` for the per-read audit.
//!
//! `Generate` (slices 5-6) routes here too, but only into the
//! admitted subset of `driver/generate_parallel.rs`: record
//! deltas are prepared on the pool, fills/tickets/cache gate /
//! record application replay serially in source order (its own
//! serial phase, not a fallback), then emission runs on the
//! pool. Everything else executes its per-item `run_stage`
//! loop on the resolved pool. `batch2` groups likewise.
//!
//! Mechanics mirror `parse1_parallel`: group pending sources by
//! compiler (`SubCompiler::*_batch` hook; `None` = per-item work
//! on the sweep pool), collect results per pending position,
//! then apply workflow bits, benchmark marks, and first-error
//! handling strictly in source order. Execution is always on
//! the resolved pool at every `jobs` (FLEX-253: `1` = pool of
//! one worker): duplicate unit targets take the pool loop.

use std::collections::{HashMap, HashSet};

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

/// Stages routed through a parallel batch1 barrier (`Generate`
/// included — admission-gated in `generate_parallel`).
pub(super) fn is_parallel_stage(stage: Stage) -> bool {
    matches!(
        stage,
        Stage::Parse2
            | Stage::Analyze1
            | Stage::Analyze2
            | Stage::Analyze3
            | Stage::Analyze4
            | Stage::Generate
            | Stage::Postprocess
    )
}

fn pass_of(stage: Stage) -> u8 {
    match stage {
        Stage::Analyze1 => 1,
        Stage::Analyze2 => 2,
        Stage::Analyze3 => 3,
        _ => 4,
    }
}

impl Driver<'_> {
    /// batch1 sweep for `Parse2`/`Analyze1..4`/`Postprocess`
    /// on the resolved pool at every `jobs` (see module doc).
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        clippy::single_match_else,
        reason = "batch1 stage sweep: grouping + hook-or-pool group execution + in-order apply (FLEX-253)"
    )]
    pub(super) fn batch1_stage(
        &mut self,
        stage: Stage,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        if stage == Stage::Generate {
            return self.batch1_generate(sources, units, symbols, pre_link);
        }
        self.external_classes_cache.invalidate();
        let mut pending: Vec<(usize, usize)> = Vec::new();
        for (si, s) in sources.iter().enumerate() {
            let idx = unit_setup::unit_idx(units, &s.name);
            if !units[idx].workflow.has(stage) {
                pending.push((si, idx));
            }
        }
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if duplicate {
            self.stage_pool_loop(stage, &pending, sources, units, symbols, pre_link);
            return Ok(());
        }
        let mut results: Vec<Option<Result<(), CompileError>>> =
            pending.iter().map(|_| None).collect();
        let mut pre_applied: Vec<bool> = vec![false; pending.len()];
        let compilers: Vec<&dyn SubCompiler> = self.compilers.clone();
        for &compiler in &compilers {
            let group: Vec<usize> = pending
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
            let by_unit: HashMap<usize, usize> =
                group.iter().map(|&pos| (pending[pos].1, pos)).collect();
            let mut staged: Vec<(usize, &Source, &mut CompilationUnit)> =
                Vec::with_capacity(group.len());
            for (ui, unit) in units.iter_mut().enumerate() {
                if let Some(&pos) = by_unit.get(&ui) {
                    staged.push((pos, &sources[pending[pos].0], unit));
                }
            }
            staged.sort_unstable_by_key(|(pos, _, _)| *pos);
            let positions: Vec<usize> = staged.iter().map(|(pos, _, _)| *pos).collect();
            let mut items: Vec<(&Source, &mut CompilationUnit)> =
                staged.into_iter().map(|(_, s, u)| (s, u)).collect();
            let group_results = match stage {
                Stage::Parse2 => compiler.parse2_batch(&mut items, self.config.jobs),
                Stage::Analyze1 | Stage::Analyze2 | Stage::Analyze3 | Stage::Analyze4 => {
                    compiler.analyze_batch(&mut items, pass_of(stage), symbols, self.config.jobs)
                }
                Stage::Postprocess => compiler.postprocess_batch(&mut items, self.config.jobs),
                _ => None,
            };
            match group_results {
                Some(group_results) => {
                    debug_assert_eq!(group_results.len(), positions.len());
                    for (pos, result) in positions.into_iter().zip(group_results) {
                        results[pos] = Some(result);
                    }
                }
                None => match stage {
                    // Pure per-item stages: distributed on the
                    // sweep pool via `par_iter` (FLEX-253).
                    Stage::Parse2 | Stage::Postprocess => {
                        use rayon::prelude::*;
                        let pool =
                            crate::adapters::pool::resolve_pool(self.config.jobs, positions.len());
                        let outcomes = pool.install(|| {
                            items
                                .par_iter_mut()
                                .map(|(source, unit)| match stage {
                                    Stage::Parse2 => compiler.parse2(source, unit),
                                    _ => compiler.postprocess(source, unit),
                                })
                                .collect::<Vec<_>>()
                        });
                        for (pos, outcome) in positions.into_iter().zip(outcomes) {
                            results[pos] = Some(outcome);
                        }
                    }
                    // Analyze needs `&mut SymbolTable` per item:
                    // per-item `run_stage` loop on the sweep pool.
                    _ => {
                        let outcomes = self.stage_pool_loop_outcomes(
                            stage, &pending, &positions, sources, units, symbols, pre_link,
                        );
                        for (pos, outcome) in positions.into_iter().zip(outcomes) {
                            results[pos] = Some(outcome);
                            pre_applied[pos] = true;
                        }
                    }
                },
            }
        }
        // Positions with no compiler at all: pool `run_stage` loop.
        let leftover: Vec<usize> = (0..pending.len())
            .filter(|&pos| results[pos].is_none())
            .collect();
        if !leftover.is_empty() {
            let outcomes = self.stage_pool_loop_outcomes(
                stage, &pending, &leftover, sources, units, symbols, pre_link,
            );
            for (pos, outcome) in leftover.into_iter().zip(outcomes) {
                results[pos] = Some(outcome);
                pre_applied[pos] = true;
            }
        }
        // Phase completion (`CompilerAPI.java:252-386`): apply every
        // item in source order; failures are recorded (first in
        // source order is the caller's break error) and the sweep
        // never aborts mid-phase — the cap break is phase-granular.
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            match results[pos].take() {
                Some(Err(e)) if pre_applied[pos] => {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(sources[si].name.clone());
                }
                Some(Ok(())) if pre_applied[pos] => {}
                Some(Ok(())) => {
                    units[idx].workflow.set(stage);
                    self.mark_source(stage, &sources[si].name);
                }
                Some(Err(e)) => {
                    self.wrap_error(e, stage, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => {
                    let e = CompileError::SubCompilerFailed {
                        stage,
                        source: sources[si].name.clone(),
                        message: "internal: missing stage outcome".to_string(),
                        kind: crate::SubCompilerFailureKind::Other,
                    };
                    self.wrap_error(e, stage, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        }
        Ok(())
    }

    /// Per-item `run_stage` loop for `positions` on the sweep
    /// pool (FLEX-253). Outcomes are raw `run_stage` results
    /// (bit/mark/wrapped-record already inside).
    #[allow(
        clippy::too_many_arguments,
        reason = "driver sweep over the shared pending/symbols/pre-link state"
    )]
    pub(super) fn stage_pool_loop_outcomes(
        &mut self,
        stage: Stage,
        pending: &[(usize, usize)],
        positions: &[usize],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Vec<Result<(), CompileError>> {
        let pool = crate::adapters::pool::resolve_pool(self.config.jobs, positions.len());
        pool.install(|| {
            positions
                .iter()
                .map(|&pos| {
                    let (si, idx) = pending[pos];
                    self.run_stage(stage, &sources[si], units, idx, symbols, pre_link)
                })
                .collect()
        })
    }

    /// Pool loop over pre-filtered pending positions (duplicate
    /// targets / declined split sweeps): the batch1 loop body,
    /// one stage only, executed on the resolved pool (FLEX-253).
    pub(super) fn stage_pool_loop(
        &mut self,
        stage: Stage,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        let positions: Vec<usize> = (0..pending.len()).collect();
        let outcomes = self.stage_pool_loop_outcomes(
            stage, pending, &positions, sources, units, symbols, pre_link,
        );
        // Phase completion (see `batch1_stage`): record and continue.
        for (&(si, _), outcome) in pending.iter().zip(outcomes) {
            if let Err(e) = outcome {
                self.record_unwrapped_error(e);
                self.errored_units.insert(sources[si].name.clone());
            }
        }
    }
}
