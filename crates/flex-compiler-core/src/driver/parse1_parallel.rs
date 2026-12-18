//! batch1 `Parse1` barrier parallelism (FLEX-1 slice 2).
//!
//! In `batch1` (`-conservative`) every unit finishes `Parse1`
//! before `resolveInheritance` registers any definitions, so
//! parse1 units are independent by construction: each reads the
//! same symbol snapshot (`parse1` never mutates the table in any
//! adapter) and writes only its own unit. This module runs that
//! sweep through the [`SubCompiler::parse1_batch`] hook where a
//! compiler supports it, collecting results per pending position
//! and applying workflow bits, benchmark marks, and first-error
//! handling strictly in source order afterwards — identical
//! observable behavior at every `jobs`, including phase
//! completion past a failing unit (`CompilerAPI.java:252-386`):
//! every item applies, failures record in source order, and the
//! caller breaks before the next phase; no link input is produced.
//!
//! `batch2` is deliberately not parallelized here: its
//! `resolveInheritance`-after-each-parse1 interleaving is
//! semantic (later parse1s see earlier units' definitions), so
//! grouping would change batch2 outcomes in edge cases. That
//! redesign is slice 3. Execution is always on the resolved
//! pool at every `jobs` (FLEX-253: `1` = pool of one worker,
//! tiny/empty inputs included): compilers without the hook (or
//! with no compiler) execute their per-item `run_stage` loop
//! on the sweep pool; duplicate unit targets take the same
//! pool loop (grouped staging would alias the unit).

use std::collections::{HashMap, HashSet};

use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

pub(super) fn same_compiler(a: &dyn SubCompiler, b: &dyn SubCompiler) -> bool {
    std::ptr::eq(
        std::ptr::from_ref::<dyn SubCompiler>(a),
        std::ptr::from_ref::<dyn SubCompiler>(b),
    )
}

impl Driver<'_> {
    /// batch1 `Parse1` sweep on the resolved pool at every
    /// `jobs` (see module doc).
    #[allow(
        clippy::cognitive_complexity,
        clippy::single_match_else,
        reason = "batch1 Parse1 sweep: grouping + hook-or-pool group execution + in-order apply (FLEX-253)"
    )]
    pub(super) fn batch1_parse1(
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
            if !units[idx].workflow.has(Stage::Parse1) {
                pending.push((si, idx));
            }
        }
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if duplicate {
            self.parse1_pool_loop(&pending, sources, units, symbols, pre_link);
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
            match compiler.parse1_batch(&mut items, symbols, self.config.jobs) {
                Some(group_results) => {
                    debug_assert_eq!(group_results.len(), positions.len());
                    for (pos, result) in positions.into_iter().zip(group_results) {
                        results[pos] = Some(result);
                    }
                }
                None => {
                    let outcomes = self.parse1_pool_loop_outcomes(
                        &pending, &positions, sources, units, symbols, pre_link,
                    );
                    for (pos, outcome) in positions.into_iter().zip(outcomes) {
                        results[pos] = Some(outcome);
                        pre_applied[pos] = true;
                    }
                }
            }
        }
        // Positions with no compiler at all: same pool loop.
        let leftover: Vec<usize> = (0..pending.len())
            .filter(|&pos| results[pos].is_none())
            .collect();
        if !leftover.is_empty() {
            let outcomes = self
                .parse1_pool_loop_outcomes(&pending, &leftover, sources, units, symbols, pre_link);
            for (pos, outcome) in leftover.into_iter().zip(outcomes) {
                results[pos] = Some(outcome);
                pre_applied[pos] = true;
            }
        }
        // Phase completion (`CompilerAPI.java:252-386`): apply every
        // item in source order, record failures, never abort
        // mid-phase (the module doc's abort note is superseded:
        // units past a failing one now carry parse1 effects AND
        // their marks, exactly as the serial continuation does).
        // Pre-applied positions already ran `run_stage` (bit/mark/
        // wrapped-record inside); only unwrapped failures record here.
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            match results[pos].take() {
                Some(Err(e)) if pre_applied[pos] => {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(sources[si].name.clone());
                }
                Some(Ok(())) if pre_applied[pos] => {}
                Some(Ok(())) => {
                    units[idx].workflow.set(Stage::Parse1);
                    self.mark_source(Stage::Parse1, &sources[si].name);
                }
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Parse1, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => {
                    let e = CompileError::SubCompilerFailed {
                        stage: Stage::Parse1,
                        source: sources[si].name.clone(),
                        message: "internal: missing parse1 outcome".to_string(),
                        kind: crate::SubCompilerFailureKind::Other,
                    };
                    self.wrap_error(e, Stage::Parse1, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        }
    }

    /// Per-item `run_stage` loop for `positions` on the sweep
    /// pool (FLEX-253: declined/no-compiler work executes on
    /// the pool, never the caller thread). Outcomes are raw
    /// `run_stage` results: bits/marks/wrapped records already
    /// happened inside; the caller records only unwrapped
    /// failures (pre-applied positions).
    #[allow(
        clippy::too_many_arguments,
        reason = "driver sweep over the shared pending/symbols/pre-link state"
    )]
    fn parse1_pool_loop_outcomes(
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
                    self.run_stage(Stage::Parse1, &sources[si], units, idx, symbols, pre_link)
                })
                .collect()
        })
    }

    /// Pool loop over pre-filtered pending positions (duplicate
    /// targets): the batch1 loop body, `Parse1` stage only,
    /// executed on the resolved pool (FLEX-253).
    fn parse1_pool_loop(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        let positions: Vec<usize> = (0..pending.len()).collect();
        let outcomes =
            self.parse1_pool_loop_outcomes(pending, &positions, sources, units, symbols, pre_link);
        // Phase completion (see `batch1_parse1`): record and continue.
        for (&(si, _), outcome) in pending.iter().zip(outcomes) {
            if let Err(e) = outcome {
                self.record_unwrapped_error(e);
                self.errored_units.insert(sources[si].name.clone());
            }
        }
    }
}
