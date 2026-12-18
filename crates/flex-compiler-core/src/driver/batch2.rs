//! `batch2` (default) wave loop (split from `driver/mod.rs`
//! for the layout cap): dependency-driven target waves via
//! `next_source::select_targets`; contiguous same-stage runs
//! and two-phase `Parse1` blocks dispatch to
//! `batch2_parallel.rs`, everything else takes the serial
//! `run_stage` step with its driver resolve interleave.

use super::next_source;
use super::unit_setup;
use crate::{CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SymbolTable};

impl Driver<'_> {
    /// `batch2` (default): dependency-driven target waves.
    /// Generated sources drain after Parse1/Parse2/Analyze1/
    /// Generate steps (`CompilerAPI.java:464,477,492,558`) and
    /// join the next wave's target selection.
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "batch2 wave loop (CompilerAPI.java:445-595) with per-stage resolve interleave (serial step on the resolved pool, FLEX-253)"
    )]
    pub(super) fn batch2(
        &mut self,
        sources: &mut Vec<Source>,
        units: &mut Vec<CompilationUnit>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        // Batch-boundary marks (`CompilerAPI.java:404-431`, details
        // >4, batch2 only): `start` at entry, then `init units` once
        // the unit list stands ready (the port initializes units in
        // `batch` before dispatch, so this span is ~0 by structure).
        if self.config.benchmark_details > 4 {
            self.benchmark.mark_total("Compiling , phase start...");
            self.benchmark.mark_total("Compiling , phase init units...");
        }
        // Error continuation (`CompilerAPI.java:445-595`): a unit's
        // stage error records and stalls only that unit (excluded
        // from later waves); peers keep advancing until the waves
        // settle or the cap/stop break fires (`failed()` checks
        // below). The first recorded error surfaces at settle.
        let errors_start = self.errors.len();
        loop {
            let targets: Vec<usize> =
                next_source::select_targets(sources, units, self.config.factor)
                    .into_iter()
                    .filter(|&si| !self.errored_units.contains(&sources[si].name))
                    .collect();
            if targets.is_empty() {
                break;
            }
            // Per-wave name->unit indices (FLEX-266): `units` only
            // appends during a wave (generated sources join the next
            // wave), so precomputed indices stay exact.
            let target_idx: Vec<usize> = {
                let positions = unit_setup::unit_positions(units);
                targets
                    .iter()
                    .map(|&si| unit_setup::unit_index(&positions, &sources[si].name))
                    .collect()
            };
            let mut tpos = 0;
            while tpos < targets.len() {
                if self.failed() {
                    return Err(CompileError::TooManyErrors {
                        count: unit_setup::error_count(&self.errors),
                    });
                }
                let idx = target_idx[tpos];
                let Some(next) = units[idx].workflow.next_pending() else {
                    tpos += 1;
                    continue;
                };
                // Contiguous same-stage run (slice 7); Parse1 never groups.
                let mut end = tpos + 1;
                while end < targets.len() {
                    let idx2 = target_idx[end];
                    if units[idx2].workflow.next_pending() == Some(next) {
                        end += 1;
                    } else {
                        break;
                    }
                }
                // FLEX-4 union restriction: the hook paths below
                // (two-phase Parse1 tails, batch analyze/parse2)
                // bypass the per-unit cache gates in `run_stage`,
                // so with the cache on only the gate-integrated
                // Generate split may parallelize; everything else
                // takes the serial step (exact pre-merge inc
                // semantics under cache).
                if end - tpos > 1 && (next == Stage::Generate || self.cache.is_none()) {
                    let run: Vec<(usize, usize)> = targets[tpos..end]
                        .iter()
                        .zip(&target_idx[tpos..end])
                        .map(|(&si, &idx)| (si, idx))
                        .collect();
                    // Slice 11: Parse1 takes the two-phase path
                    // (catalog-free prepare + serial replay).
                    let handled = if next == Stage::Parse1 {
                        self.batch2_parse1_two_phase(&run, sources, units, symbols, pre_link)?
                    } else {
                        self.batch2_run(next, &run, sources, units, symbols, pre_link)?
                    };
                    if handled {
                        if matches!(
                            next,
                            Stage::Parse1 | Stage::Parse2 | Stage::Analyze1 | Stage::Generate
                        ) {
                            for &(si, _) in &run {
                                self.add_generated_sources(sources, units, symbols, si..si + 1)?;
                            }
                        }
                        // The generate-arm `resolveExpression`
                        // (`CompilerAPI.java:559`) fires per unit
                        // inside the sweep apply loop (before this
                        // drain; marks stay jobs-invariant).
                        tpos = end;
                        continue;
                    }
                }
                // FLEX-253: the serial step (stage + resolve
                // interleave + generated drain) runs on the
                // resolved pool; its `?` surfaces after install.
                let si = targets[tpos];
                let pool = crate::adapters::pool::resolve_pool(self.config.jobs, 1);
                let step = pool.install(|| -> Result<(), CompileError> {
                    let mut stage_ok = false;
                    match self.run_stage(next, &sources[si], units, idx, symbols, pre_link) {
                        Ok(()) => {
                            stage_ok = true;
                            match next {
                                Stage::Parse1 => self.resolve_inheritance(sources, units, symbols),
                                Stage::Analyze1 => self.resolve_namespace(units, symbols),
                                Stage::Analyze2 => {
                                    self.resolve_type(units, symbols);
                                    self.resolve_expressions(units, symbols);
                                }
                                _ => {}
                            }
                        }
                        Err(e) => {
                            self.record_unwrapped_error(e);
                            self.errored_units.insert(sources[si].name.clone());
                        }
                    }
                    if matches!(
                        next,
                        Stage::Parse1 | Stage::Parse2 | Stage::Analyze1 | Stage::Generate
                    ) {
                        self.add_generated_sources(sources, units, symbols, si..si + 1)?;
                    }
                    // Generate/postprocess-arm `resolveExpression`
                    // (`CompilerAPI.java:559` after the generate drain,
                    // `:577` after postprocess), on stage success as
                    // with the analyze2 arm above.
                    if stage_ok && matches!(next, Stage::Generate | Stage::Postprocess) {
                        self.resolve_expressions(units, symbols);
                    }
                    Ok(())
                });
                step?;
                tpos += 1;
            }
        }
        Self::mark_done(units);
        if self.errors.len() > errors_start {
            return Err(self.errors[errors_start].clone());
        }
        Ok(())
    }
}
