//! `batch1` (`-conservative`, `CompilerAPI.java:252-386`): the
//! start/end window loop. `preprocess`/`parse1` run over the
//! current window; the remaining phases run over the full source
//! list (workflow-bit guards skip completed units, as Java's
//! stage functions do). Windows grow at `addGeneratedSources`
//! (`:279,:309,:380`): appended sources restart the loop so they
//! pass every phase in the same batch. Phase errors complete the
//! phase, then break before later phases/resolves (`:283-287` et
//! seq.); the cap/stop break is likewise checked between phases.

use std::collections::{HashMap, HashSet, VecDeque};

use super::stage_parallel;
use super::unit_setup;
use crate::{CompilationUnit, CompileError, Driver, PreLink, Source, Stage, SymbolTable};
use ash_prelink::diag::{DiagnosticBlock, join_blocks};

/// Inheritance-graph name normalization: `:`-less names borrow (no
/// allocation); `:` names map to the dotted form exactly as the
/// earlier unconditional `replace(':', ".")` did.
fn normalized(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains(':') {
        std::borrow::Cow::Owned(name.replace(':', "."))
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

impl Driver<'_> {
    #[expect(
        clippy::cognitive_complexity,
        reason = "direct transcription of the Java window loop (CompilerAPI.java:252-386)"
    )]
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
            // `sortInheritance` (`:289`, impl `:3413-3450`).
            if let Err(e) = self.sort_inheritance(sources, units) {
                break_error = Some(e);
                break 'outer;
            }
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
            // Early `resolveExpression` (`CompilerAPI.java:334-340`):
            // gated on `strict || warnings` (`config.strict() ||
            // config.warnings()`); the strict `resolveImportStatements`
            // arm (`:330-333`) rides inside `resolve_type`.
            if self.config.strict || self.config.warnings {
                self.resolve_expressions(units, symbols);
            }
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
            // Unconditional second `resolveExpression`
            // (`CompilerAPI.java:379`), before the postprocess
            // `addGeneratedSources` drain (`:380`). Pending-only:
            // expressions recorded after analyze2 (none from the ASC
            // harvest, which transfers at analyze2 only) promote
            // here; otherwise a no-op sweep.
            self.resolve_expressions(units, symbols);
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
        // Slice 2/3a/4/5 barriers execute on the resolved pool
        // in batch1 (`*_parallel`) at every `jobs`.
        // Parse-cache on: parse barriers stay on the per-unit
        // `run_stage` loop so the per-unit gate sees every unit
        // (the loop itself runs on the resolved pool).
        if stage == Stage::Parse1 && self.cache.is_none() {
            self.batch1_parse1(slice, units, symbols, pre_link);
        } else if stage == Stage::Preprocess {
            self.batch1_preprocess(slice, units, symbols, pre_link);
        } else if stage_parallel::is_parallel_stage(stage) && self.cache.is_none() {
            self.batch1_stage(stage, slice, units, symbols, pre_link)?;
        } else {
            // per-unit sweep loop on the resolved pool.
            // Indices precomputed: the map would borrow
            // `units` across the loop's `&mut` stage calls.
            let idxs: Vec<usize> = {
                let positions = unit_setup::unit_positions(units);
                slice
                    .iter()
                    .map(|s| unit_setup::unit_index(&positions, &s.name))
                    .collect()
            };
            crate::pool::resolve_pool(self.config.jobs, slice.len()).install(|| {
                for (s, &idx) in slice.iter().zip(&idxs) {
                    // Workflow-bit guard (as in Java's stage functions):
                    // completed units (incl. pre-window passes) skip.
                    if units[idx].workflow.has(stage) {
                        continue;
                    }
                    if let Err(e) = self.run_stage(stage, s, units, idx, symbols) {
                        self.record_unwrapped_error(e);
                        self.errored_units.insert(s.name.clone());
                    }
                }
            });
        }
        if self.errors.len() > errors_start {
            return Err(unit_setup::settle_failure(&self.errors[errors_start..]));
        }
        if self.failed() {
            return Err(unit_setup::too_many_errors(&self.errors));
        }
        Ok(())
    }

    /// `sortInheritance` (`CompilerAPI.java:3413-3450` over
    /// `Algorithms.topologicalSort`,
    /// `util/graph/Algorithms.java:48-90`): Kahn's algorithm over
    /// the inheritance graph — vertices in source order (Java ids
    /// are `addVertex` insertion order), initial queue = degree-0
    /// vertices in id order, FIFO visits decrementing successors
    /// in edge-addition order. On success sources+units reorder
    /// in lockstep to the visit order; on cycle (vertices missing
    /// from the sort) each missing unit records a
    /// `CircularInheritance` diagnostic and the caller breaks
    /// without reordering. Edges are kind-`i` deps here (Java:
    /// `resolveInheritance` igraph edges, deduped, self-edges
    /// skipped); targets with no staged source (SWC-served in the
    /// port, staged sources in Java) contribute no vertex.
    fn sort_inheritance(
        &mut self,
        sources: &mut Vec<Source>,
        units: &mut Vec<CompilationUnit>,
    ) -> Result<(), CompileError> {
        let n = sources.len();
        // One name->unit index for both passes (was two
        // linear `unit_idx` scans per source).
        let positions = unit_setup::unit_positions(units);
        // Definition -> staged source position (first wins, as in
        // symbol registration order over current units order).
        let mut def_source: HashMap<String, usize> = HashMap::new();
        for (pos, source) in sources.iter().enumerate() {
            let unit = &units[unit_setup::unit_index(&positions, &source.name)];
            for def in unit.defs.definitions() {
                def_source
                    .entry(normalized(&def.to_string()).into_owned())
                    .or_insert(pos);
            }
        }
        let mut successors: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut in_degree = vec![0_usize; n];
        for (derived, source) in sources.iter().enumerate() {
            let unit = &units[unit_setup::unit_index(&positions, &source.name)];
            for dep in &unit.deps.list {
                if !dep.kind.contains(ash_ids::DepKinds::INHERITANCE) {
                    continue;
                }
                let dep_dotted = dep.name.to_string();
                let Some(&base) = def_source.get(normalized(&dep_dotted).as_ref()) else {
                    continue;
                };
                if base == derived || successors[base].contains(&derived) {
                    continue;
                }
                successors[base].push(derived);
                in_degree[derived] += 1;
            }
        }
        let mut queue: VecDeque<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
        let mut tsort: Vec<usize> = Vec::with_capacity(n);
        while let Some(v) = queue.pop_front() {
            tsort.push(v);
            for &succ in &successors[v] {
                in_degree[succ] -= 1;
                if in_degree[succ] == 0 {
                    queue.push_back(succ);
                }
            }
        }
        if tsort.len() < n {
            let missing: Vec<String> = sources
                .iter()
                .enumerate()
                .filter(|(pos, _)| !tsort.contains(pos))
                .map(|(_, s)| s.name.clone())
                .collect();
            let mut first = None;
            for name in &missing {
                let (body, records) = join_blocks(&[DiagnosticBlock::file_error(
                    name,
                    "The definition is in circular inheritance.",
                )
                .with_code(ash_resolve::ReportedCode::Link)]);
                let error = CompileError::ReportedDiagnostics {
                    source: name.clone(),
                    body,
                    errors: 1,
                    records,
                };
                self.errors.push(error.clone());
                self.errored_units.insert(name.clone());
                first.get_or_insert(error);
            }
            return Err(first.unwrap_or(CompileError::ForcedStop));
        }
        // Reorder lockstep; source-less units (postRun stamp) keep
        // their relative order after the sorted sourced units.
        let old_sources = sources.clone();
        let mut by_name: HashMap<String, CompilationUnit> = HashMap::new();
        let mut unsourced: Vec<CompilationUnit> = Vec::new();
        for unit in std::mem::take(units) {
            if old_sources.iter().any(|s| s.name == unit.source_name) {
                by_name.insert(unit.source_name.clone(), unit);
            } else {
                unsourced.push(unit);
            }
        }
        *sources = tsort.iter().map(|&i| old_sources[i].clone()).collect();
        *units = tsort
            .iter()
            .map(|&i| {
                by_name.remove(&old_sources[i].name).unwrap_or_else(|| {
                    let mut unit = CompilationUnit::for_source(&old_sources[i]);
                    unit.stamp_unit_id(ash_ids::UnitId::new(u32::try_from(i).unwrap_or(u32::MAX)));
                    unit
                })
            })
            .collect();
        units.extend(unsourced);
        Ok(())
    }
}
