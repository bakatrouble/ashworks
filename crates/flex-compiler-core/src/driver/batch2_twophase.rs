//! batch2 two-phase `Parse1` blocks (FLEX-1 slice 11, split from
//! `batch2_parallel.rs` for the layout cap): catalog-free prepare
//! in parallel, serial replay in target order.

use std::collections::{HashMap, HashSet};

use super::parse1_parallel::same_compiler;
use super::unit_setup;
use crate::{
    CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SubCompiler, SymbolTable,
};

impl Driver<'_> {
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
    #[allow(
        clippy::too_many_lines,
        reason = "two-phase prepare+replay mirrors the serial parse1 interleave in one sweep"
    )]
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
        // positions `None` — replay runs the pool-loop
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
        self.batch2_parse1_replay(block, &mut results, sources, units, symbols, pre_link)?;
        Ok(true)
    }

    /// Phase B replay for the two-phase Parse1 block (extracted
    /// for the layout/complexity caps): serial replay in target
    /// order. Item failures record and stall only their unit
    /// (batch2 continuation, `CompilerAPI.java:445-595`): the
    /// scoped resolve after a failed unit would be a no-op anyway
    /// (committed = Parse1 bit set), so it is skipped exactly as
    /// serially.
    #[allow(
        clippy::too_many_arguments,
        reason = "driver sweep over the shared block/symbols/pre-link state"
    )]
    fn batch2_parse1_replay(
        &mut self,
        block: &[(usize, usize)],
        results: &mut [Option<crate::api::Parse1Prepared>],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        // Phase B (serial replay in target order). Item failures
        // record and stall only their unit (batch2 continuation,
        // `CompilerAPI.java:445-595`): the scoped resolve after a
        // failed unit would be a no-op anyway (committed = Parse1
        // bit set), so it is skipped exactly as serially.
        // FLEX-253: whole replay (incl. declined-unit `run_stage`
        // fallbacks) on the resolved pool, once per block.
        let pool = crate::adapters::pool::resolve_pool(self.config.jobs, block.len());
        pool.install(|| -> Result<(), CompileError> {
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
                        match self.run_stage(
                            Stage::Parse1,
                            &sources[si],
                            units,
                            idx,
                            symbols,
                            pre_link,
                        ) {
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
            Ok(())
        })
    }
}
