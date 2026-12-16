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
    pub(super) fn batch2(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        loop {
            let targets = next_source::select_targets(sources, units, self.config.factor);
            if targets.is_empty() {
                break;
            }
            let mut tpos = 0;
            while tpos < targets.len() {
                if self.failed() {
                    return Err(CompileError::TooManyErrors {
                        count: unit_setup::error_count(&self.errors),
                    });
                }
                let s = &sources[targets[tpos]];
                let idx = unit_setup::unit_idx(units, &s.name);
                let Some(next) = units[idx].workflow.next_pending() else {
                    tpos += 1;
                    continue;
                };
                // Contiguous same-stage run (slice 7); Parse1 never groups.
                let mut end = tpos + 1;
                while end < targets.len() {
                    let idx2 = unit_setup::unit_idx(units, &sources[targets[end]].name);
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
                if self.config.jobs > 1
                    && end - tpos > 1
                    && (next == Stage::Generate || self.cache.is_none())
                {
                    let run: Vec<(usize, usize)> = targets[tpos..end]
                        .iter()
                        .map(|&si| (si, unit_setup::unit_idx(units, &sources[si].name)))
                        .collect();
                    // Slice 11: Parse1 takes the two-phase path
                    // (catalog-free prepare + serial replay).
                    let handled = if next == Stage::Parse1 {
                        self.batch2_parse1_two_phase(&run, sources, units, symbols, pre_link)?
                    } else {
                        self.batch2_run(next, &run, sources, units, symbols, pre_link)?
                    };
                    if handled {
                        tpos = end;
                        continue;
                    }
                }
                self.run_stage(next, s, units, idx, symbols, pre_link)?;
                match next {
                    Stage::Parse1 => self.resolve_inheritance(sources, units, symbols),
                    Stage::Analyze1 => self.resolve_namespace(units, symbols),
                    Stage::Analyze2 => {
                        self.resolve_type(units, symbols);
                        self.resolve_expressions(units, symbols);
                    }
                    _ => {}
                }
                tpos += 1;
            }
        }
        Self::mark_done(units);
        Ok(())
    }
}
