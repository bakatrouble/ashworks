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
//!   is not hooked, so those compilers take the serial fallback)
//!   reads the snapshot plus the now-`Sync` `AbcCache` and
//!   `SourcePath` memo caches — every answer is a pure function
//!   of the snapshot/bytes, duplicate parses are discarded
//!   first-insert-wins (slice-2 policy) — and writes only its own
//!   unit. See `adapters/asc/analyze.rs` for the per-read audit.
//!
//! `Generate` (slice 5) routes here too, but only into the
//! admitted subset of `driver/generate_parallel.rs`: the serial
//! fills are replayed in source order first (they read
//! generate-time sibling state — embeds recorded only at
//! generate, `Generate` workflow bits, the ticket simulation's
//! dependency snapshot), and parallel emission runs only when
//! the replay is provably exact (no cache, ticket-inert
//! pre-link, single `supports_generate_batch` compiler, no
//! embed/include text, no `trace`-named or `IEventDispatcher`
//! interface definitions). Everything else takes the exact
//! serial `run_stage` path. `batch2` likewise stays serial.
//!
//! Mechanics mirror `parse1_parallel`: group pending sources by
//! compiler (`SubCompiler::*_batch` hook, default `None` = serial
//! for that unit), collect results per pending position, then
//! apply workflow bits, benchmark marks, and first-error handling
//! strictly in source order. `jobs=1`, singletons, duplicate unit
//! targets, and hook-less compilers take the exact serial
//! `run_stage` path and never spawn a pool.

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
    /// batch1 sweep for `Parse2`/`Analyze1..4`/`Postprocess`:
    /// parallel hook path when `jobs > 1`, serial otherwise.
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
        let mut pending: Vec<(usize, usize)> = Vec::new();
        for (si, s) in sources.iter().enumerate() {
            let idx = unit_setup::unit_idx(units, &s.name);
            if !units[idx].workflow.has(stage) {
                pending.push((si, idx));
            }
        }
        let mut seen = HashSet::new();
        let duplicate = pending.iter().any(|&(_, idx)| !seen.insert(idx));
        if self.config.jobs <= 1 || pending.len() <= 1 || duplicate {
            return self.stage_serial(stage, &pending, sources, units, symbols, pre_link);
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
            let group_results = match stage {
                Stage::Parse2 => compiler.parse2_batch(&mut items, self.config.jobs),
                Stage::Analyze1 | Stage::Analyze2 | Stage::Analyze3 | Stage::Analyze4 => {
                    compiler.analyze_batch(&mut items, pass_of(stage), symbols, self.config.jobs)
                }
                Stage::Postprocess => compiler.postprocess_batch(&mut items, self.config.jobs),
                _ => None,
            };
            if let Some(group_results) = group_results {
                debug_assert_eq!(group_results.len(), positions.len());
                for (pos, result) in positions.into_iter().zip(group_results) {
                    results[pos] = Some(result);
                }
            }
        }
        for (pos, &(si, idx)) in pending.iter().enumerate() {
            if self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            match results[pos].take() {
                Some(Ok(())) => {
                    units[idx].workflow.set(stage);
                    self.mark_source(stage, &sources[si].name);
                }
                Some(Err(e)) => return Err(self.wrap_error(e, stage, &sources[si])),
                None => {
                    self.run_stage(stage, &sources[si], units, idx, symbols, pre_link)?;
                }
            }
        }
        Ok(())
    }

    /// Serial sweep over pre-filtered pending positions (the
    /// batch1 loop body, one stage only).
    pub(super) fn stage_serial(
        &mut self,
        stage: Stage,
        pending: &[(usize, usize)],
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        for &(si, idx) in pending {
            if self.failed() {
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            self.run_stage(stage, &sources[si], units, idx, symbols, pre_link)?;
        }
        Ok(())
    }
}
