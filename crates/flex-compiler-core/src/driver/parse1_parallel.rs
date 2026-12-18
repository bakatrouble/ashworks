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
//! observable behavior to the serial sweep, including phase
//! completion past a failing unit (`CompilerAPI.java:252-386`):
//! every item applies, failures record in source order, and the
//! caller breaks before the next phase; no link input is produced.
//!
//! `batch2` is deliberately not parallelized here: its
//! `resolveInheritance`-after-each-parse1 interleaving is
//! semantic (later parse1s see earlier units' definitions), so
//! grouping would change batch2 outcomes in edge cases. That
//! redesign is slice 3. `jobs <= 1`, singletons, duplicate unit
//! targets, and compilers without the hook all take the exact
//! serial path and never spawn a pool.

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
    /// batch1 `Parse1` sweep: parallel hook path when `jobs > 1`,
    /// serial `run_stage` path otherwise (see module doc).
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
        if self.config.jobs <= 1 || pending.len() <= 1 || duplicate {
            self.parse1_serial(&pending, sources, units, symbols, pre_link);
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
            if let Some(group_results) =
                compiler.parse1_batch(&mut items, symbols, self.config.jobs)
            {
                debug_assert_eq!(group_results.len(), positions.len());
                for (pos, result) in positions.into_iter().zip(group_results) {
                    results[pos] = Some(result);
                }
            }
        }
        // Phase completion (`CompilerAPI.java:252-386`): apply every
        // item in source order, record failures, never abort
        // mid-phase (the module doc's abort note is superseded:
        // units past a failing one now carry parse1 effects AND
        // their marks, exactly as the serial continuation does).
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            match results[pos].take() {
                Some(Ok(())) => {
                    units[idx].workflow.set(Stage::Parse1);
                    self.mark_source(Stage::Parse1, &sources[si].name);
                }
                Some(Err(e)) => {
                    self.wrap_error(e, Stage::Parse1, &sources[si]);
                    self.errored_units.insert(sources[si].name.clone());
                }
                None => {
                    if let Err(e) =
                        self.run_stage(Stage::Parse1, &sources[si], units, idx, symbols, pre_link)
                    {
                        self.record_unwrapped_error(e);
                        self.errored_units.insert(sources[si].name.clone());
                    }
                }
            }
        }
    }

    /// Serial `Parse1` sweep over pre-filtered pending positions
    /// (the batch1 loop body, `Parse1` stage only).
    fn parse1_serial(
        &mut self,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) {
        // FLEX-253: serial sweep on one spawned worker.
        // Phase completion (see `batch1_parse1`): record and continue.
        crate::adapters::pool::run_on_worker(|| {
            for &(si, idx) in pending {
                if let Err(e) =
                    self.run_stage(Stage::Parse1, &sources[si], units, idx, symbols, pre_link)
                {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(sources[si].name.clone());
                }
            }
        });
    }
}
