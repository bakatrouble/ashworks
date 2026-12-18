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
//! and first-error handling strictly in source order. `jobs=1`,
//! singletons, duplicate unit targets, and hook-less compilers
//! take the exact serial `run_stage` path and never spawn a pool.

use std::collections::HashSet;

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

impl Driver<'_> {
    /// batch1 `Preprocess` sweep: parallel hook path when
    /// `jobs > 1`, serial `run_stage` path otherwise.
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
        if self.config.jobs <= 1 || pending.len() <= 1 || duplicate {
            self.preprocess_serial(&pending, sources, units, symbols, pre_link);
            return;
        }
        let mut results: Vec<Option<Result<(), CompileError>>> =
            pending.iter().map(|_| None).collect();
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
            if let Some(group_results) = compiler.preprocess_batch(&group_sources, self.config.jobs)
            {
                debug_assert_eq!(group_results.len(), group.len());
                for (pos, result) in group.into_iter().zip(group_results) {
                    results[pos] = Some(result);
                }
            }
        }
        // Phase completion (`CompilerAPI.java:252-386`): apply every
        // item in source order, record failures, never abort
        // mid-phase — identical to the serial sweep.
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            match results[pos].take() {
                Some(Ok(())) => {
                    units[idx].workflow.set(Stage::Preprocess);
                    self.mark_source(Stage::Preprocess, &sources[si].name);
                }
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Preprocess, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => {
                    if let Err(e) = self.run_stage(
                        Stage::Preprocess,
                        &sources[si],
                        units,
                        idx,
                        symbols,
                        pre_link,
                    ) {
                        self.record_unwrapped_error(e);
                        self.errored_units.insert(sources[si].name.clone());
                    }
                }
            }
        }
    }

    /// Serial `Preprocess` sweep over pre-filtered pending
    /// positions (the batch1 loop body, `Preprocess` stage only).
    fn preprocess_serial(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        // FLEX-253: serial sweep on one spawned worker.
        // Phase completion (see `batch1_preprocess`): record and continue.
        crate::adapters::pool::run_on_worker(|| {
            for &(si, idx) in pending {
                if let Err(e) = self.run_stage(
                    Stage::Preprocess,
                    &sources[si],
                    units,
                    idx,
                    symbols,
                    pre_link,
                ) {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        });
    }
}
