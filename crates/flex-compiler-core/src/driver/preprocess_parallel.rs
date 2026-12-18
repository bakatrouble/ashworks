//! batch1 `Preprocess` barrier parallelism (FLEX-1 slice 3a).
//!
//! Purity audit (the slice-2 `parse1_batch` argument, stronger
//! here): `preprocess(&self, source)` takes neither a symbol
//! table nor a unit, so it cannot read or mutate either;
//! `AscAdapter::preprocess` (the only batch implementor) reads
//! only `self.defines` — immutable for the compile — and the
//! source/includes on disk, then runs a fresh per-call
//! `asc-frontend` parser. No cache is touched. Units are thus
//! independent at the batch1 barrier by construction, exactly
//! as for `Parse1`; this module mirrors `parse1_parallel`:
//! group pending sources by compiler, collect hook results per
//! pending position, then apply workflow bits, benchmark marks,
//! and first-error handling strictly in source order. Execution
//! is always on the resolved pool at every `jobs` (FLEX-253:
//! `1` = pool of one worker): hook-less compilers run the
//! per-item `preprocess` work via `par_iter` on the sweep pool,
//! duplicate unit targets take the pool `run_stage` loop.

use std::collections::HashSet;

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

impl Driver<'_> {
    /// batch1 `Preprocess` sweep on the resolved pool at
    /// every `jobs` (see module doc).
    #[allow(
        clippy::cognitive_complexity,
        clippy::single_match_else,
        reason = "batch1 Preprocess sweep: grouping + hook-or-pool group execution + in-order apply (FLEX-253)"
    )]
    pub(super) fn batch1_preprocess(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        self.external_classes_cache.invalidate();
        let mut pending: Vec<(usize, usize)> = Vec::new();
        for (si, s) in sources.iter().enumerate() {
            let idx = unit_setup::unit_idx(units, &s.name);
            if !units[idx].workflow.has(Stage::Preprocess) {
                pending.push((si, idx));
            }
        }
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if duplicate {
            self.preprocess_pool_loop(&pending, sources, units, symbols, pre_link);
            return;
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
            let group_sources: Vec<&Source> =
                group.iter().map(|&pos| &sources[pending[pos].0]).collect();
            let group_results = match compiler.preprocess_batch(&group_sources, self.config.jobs) {
                Some(group_results) => group_results,
                None => {
                    // Declined capability: per-item `preprocess`
                    // work via `par_iter` on the sweep pool.
                    use rayon::prelude::*;
                    let pool = crate::adapters::pool::resolve_pool(self.config.jobs, group.len());
                    pool.install(|| {
                        group_sources
                            .par_iter()
                            .map(|source| compiler.preprocess(source))
                            .collect()
                    })
                }
            };
            debug_assert_eq!(group_results.len(), group.len());
            for (pos, result) in group.into_iter().zip(group_results) {
                results[pos] = Some(result);
            }
        }
        // Positions with no compiler at all: pool `run_stage` loop.
        let leftover: Vec<usize> = (0..pending.len())
            .filter(|&pos| results[pos].is_none())
            .collect();
        if !leftover.is_empty() {
            let outcomes = self.preprocess_pool_loop_outcomes(
                &pending, &leftover, sources, units, symbols, pre_link,
            );
            for (pos, outcome) in leftover.into_iter().zip(outcomes) {
                results[pos] = Some(outcome);
                pre_applied[pos] = true;
            }
        }
        // Phase completion (`CompilerAPI.java:252-386`): apply every
        // item in source order, record failures, never abort
        // mid-phase — identical to the serial sweep.
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            match results[pos].take() {
                Some(Err(e)) if pre_applied[pos] => {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(sources[si].name.clone());
                }
                Some(Ok(())) if pre_applied[pos] => {}
                Some(Ok(())) => {
                    units[idx].workflow.set(Stage::Preprocess);
                    self.mark_source(Stage::Preprocess, &sources[si].name);
                }
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Preprocess, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => {
                    let e = CompileError::SubCompilerFailed {
                        stage: Stage::Preprocess,
                        source: sources[si].name.clone(),
                        message: "internal: missing preprocess outcome".to_string(),
                        kind: crate::SubCompilerFailureKind::Other,
                    };
                    self.wrap_error(e, Stage::Preprocess, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        }
    }

    /// Per-item `run_stage` loop for `positions` on the sweep
    /// pool (FLEX-253). Outcomes are raw `run_stage` results
    /// (bit/mark/wrapped-record already inside).
    #[allow(
        clippy::too_many_arguments,
        reason = "driver sweep over the shared pending/symbols/pre-link state"
    )]
    fn preprocess_pool_loop_outcomes(
        &mut self,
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
                    self.run_stage(
                        Stage::Preprocess,
                        &sources[si],
                        units,
                        idx,
                        symbols,
                        pre_link,
                    )
                })
                .collect()
        })
    }

    /// Pool loop over pre-filtered pending positions (duplicate
    /// targets): the batch1 loop body, `Preprocess` stage only.
    fn preprocess_pool_loop(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        let positions: Vec<usize> = (0..pending.len()).collect();
        let outcomes = self
            .preprocess_pool_loop_outcomes(pending, &positions, sources, units, symbols, pre_link);
        // Phase completion (see `batch1_preprocess`): record and continue.
        for (&(si, _), outcome) in pending.iter().zip(outcomes) {
            if let Err(e) = outcome {
                self.record_unwrapped_error(e);
                self.errored_units.insert(sources[si].name.clone());
            }
        }
    }
}
