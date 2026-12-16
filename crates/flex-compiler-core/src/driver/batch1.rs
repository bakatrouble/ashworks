//! `batch1` (`-conservative`, `CompilerAPI.java:252-386`): the
//! start/end window loop. `preprocess`/`parse1` run over the
//! current window; the remaining phases run over the full source
//! list (workflow-bit guards skip completed units, as Java's
//! stage functions do). Windows grow at `addGeneratedSources`
//! (`:279,:309,:380`): appended sources restart the loop so they
//! pass every phase in the same batch. Phase errors complete the
//! phase, then break before later phases/resolves (`:283-287` et
//! seq.); the cap/stop break is likewise checked between phases.

use std::collections::HashSet;

use super::stage_parallel;
use super::unit_setup;
use crate::{CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SymbolTable};

impl Driver<'_> {
    pub(super) fn batch1(
        &mut self,
        sources: &mut Vec<Source>,
        units: &mut Vec<CompilationUnit>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let mut start = 0;
        let mut end = sources.len();
        let mut break_error: Option<CompileError> = None;
        'outer: while start < end {
            macro_rules! phase {
                ($stage:expr, $src:expr) => {
                    if let Err(e) = self.batch1_phase($stage, $src, units, symbols, pre_link) {
                        break_error = Some(e);
                        break 'outer;
                    }
                };
            }
            phase!(Stage::Preprocess, &sources[start..end]);
            phase!(Stage::Parse1, &sources[start..end]);
            let window: HashSet<String> =
                sources[start..end].iter().map(|s| s.name.clone()).collect();
            self.resolve_inheritance_scoped(units, symbols, &|unit: &CompilationUnit| {
                window.contains(&unit.source_name)
            });
            self.add_generated_sources(sources, units, symbols, start..end)?;
            start = end;
            end = sources.len();
            if start < end {
                continue 'outer;
            }
            // `sortInheritance` (`:288`) has no port counterpart stage:
            // registration order is units order throughout.
            phase!(Stage::Parse2, &sources[..]);
            phase!(Stage::Analyze1, &sources[..]);
            self.resolve_namespace(units, symbols);
            self.add_generated_sources(sources, units, symbols, 0..end)?;
            start = end;
            end = sources.len();
            if start < end {
                continue 'outer;
            }
            phase!(Stage::Analyze2, &sources[..]);
            self.resolve_type(units, symbols);
            self.resolve_expressions(units, symbols);
            start = end;
            end = sources.len();
            if start < end {
                continue 'outer;
            }
            phase!(Stage::Analyze3, &sources[..]);
            phase!(Stage::Analyze4, &sources[..]);
            phase!(Stage::Generate, &sources[..]);
            // `markDone` (`:370`): after generate, before postprocess.
            Self::mark_done(units);
            phase!(Stage::Postprocess, &sources[..]);
            self.add_generated_sources(sources, units, symbols, 0..end)?;
            start = end;
            end = sources.len();
        }
        // `adjustQNames` runs on every exit path (`:386`); the port's
        // batch-end action is `markDone` (idempotent).
        Self::mark_done(units);
        match break_error {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// One batch1 phase over `slice`: parallel barrier dispatch
    /// exactly as the pre-window loop, else the serial sweep.
    /// Item failures record into `self.errors` (phase completion);
    /// returns the first new error, or the cap error, as the break.
    fn batch1_phase(
        &mut self,
        stage: Stage,
        slice: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let errors_start = self.errors.len();
        // Slice 2/3a/4/5 barriers parallelize in batch1 (`*_parallel`).
        // Parse-cache on: parse barriers stay serial so the
        // per-unit gate in `run_stage` sees every unit.
        if stage == Stage::Parse1 && self.config.jobs > 1 && self.cache.is_none() {
            self.batch1_parse1(slice, units, symbols, pre_link);
        } else if stage == Stage::Preprocess && self.config.jobs > 1 {
            self.batch1_preprocess(slice, units, symbols, pre_link);
        } else if stage_parallel::is_parallel_stage(stage)
            && self.config.jobs > 1
            && self.cache.is_none()
        {
            self.batch1_stage(stage, slice, units, symbols, pre_link)?;
        } else {
            for s in slice {
                let idx = unit_setup::unit_idx(units, &s.name);
                // Workflow-bit guard (as in Java's stage functions):
                // completed units (incl. pre-window passes) skip.
                if units[idx].workflow.has(stage) {
                    continue;
                }
                if let Err(e) = self.run_stage(stage, s, units, idx, symbols, pre_link) {
                    self.record_unwrapped_error(e);
                    self.errored_units.insert(s.name.clone());
                }
            }
        }
        if self.errors.len() > errors_start {
            return Err(self.errors[errors_start].clone());
        }
        if self.failed() {
            return Err(CompileError::TooManyErrors {
                count: unit_setup::error_count(&self.errors),
            });
        }
        Ok(())
    }
}
