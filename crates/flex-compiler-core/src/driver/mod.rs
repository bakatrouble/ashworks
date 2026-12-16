//! The `CompilerAPI.compile` driver: scheduling, dispatch, and link handoff.

mod batch2;
mod batch2_parallel;
mod bundles;
mod cache_hook;
mod generate_parallel;
pub mod next_source;
mod parse1_parallel;
mod preprocess_parallel;
mod resolve;
mod stage_parallel;
mod unit_setup;

use crate::{
    Benchmark, CompilationUnit, CompileConfig, CompileError, PreCompileExtension, PreCompileInputs,
    PreLink, Source, Stage, SubCompiler, SymbolTable, Workflow,
};

/// Repetition caps (`CompilerAPI.java:1591`, `:1628`).
pub const MAX_PRELINK_ROUNDS: usize = 1000;
pub const MAX_EXTRA_SOURCE_ROUNDS: usize = 1000;

#[derive(Debug)]
pub struct LinkInput {
    pub units: Vec<CompilationUnit>,
}

impl LinkInput {
    #[must_use]
    pub fn unit_count(&self) -> usize {
        self.units.len()
    }
}
/// The `CompilerAPI.compile` driver: scheduling, dispatch, link handoff.
pub struct Driver<'a> {
    pub config: CompileConfig,
    pub compilers: Vec<&'a dyn SubCompiler>,
    pub benchmark: &'a mut dyn Benchmark,
    /// `IPreCompileExtension` instances (`CompilerAPI.java:1431-1437`).
    pub extensions: Vec<&'a dyn PreCompileExtension>,
    pub errors: Vec<CompileError>,
    /// Sources whose last stage errored this compile (`batch2`
    /// wave gating, `CompilerAPI.java:640-780` logger checks):
    /// excluded from later waves so a failed unit stalls instead
    /// of retrying the failing stage.
    errored_units: std::collections::HashSet<String>,
    stop_requested: bool,
    /// Persistent per-unit cache (slice 1), when configured + openable.
    cache: Option<crate::PersistentCache>,
    /// Slice 14: per-unit registered-definition watermarks
    /// for incremental `resolveInheritance` registration
    /// (cleared per `batch` call; see `driver/resolve.rs`).
    registered_defs: Vec<usize>,
    /// Slice 15: serial generate's shared merged external-class
    /// table (reused while censuses are unchanged; invalidated at
    /// stage/batch/parallel-hook boundaries).
    external_classes_cache: unit_setup::ExternalClassCache,
}

impl<'a> Driver<'a> {
    pub fn new(
        config: CompileConfig,
        compilers: Vec<&'a dyn SubCompiler>,
        benchmark: &'a mut dyn Benchmark,
    ) -> Self {
        Self::with_extensions(config, compilers, benchmark, Vec::new())
    }

    /// Registers pre-compile extensions run before the first batch.
    #[must_use]
    pub fn with_extensions(
        config: CompileConfig,
        compilers: Vec<&'a dyn SubCompiler>,
        benchmark: &'a mut dyn Benchmark,
        extensions: Vec<&'a dyn PreCompileExtension>,
    ) -> Self {
        let cache = cache_hook::open_cache(&config);
        Driver {
            config,
            compilers,
            benchmark,
            extensions,
            errors: Vec::new(),
            errored_units: std::collections::HashSet::new(),
            stop_requested: false,
            cache,
            registered_defs: Vec::new(),
            external_classes_cache: unit_setup::ExternalClassCache::default(),
        }
    }

    pub fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    fn failed(&self) -> bool {
        // `tooManyErrors()` (`CompilerAPI.java:4851-4853`).
        self.stop_requested || unit_setup::error_count(&self.errors) > self.config.max_errors
    }

    /// First compiler supporting `source`'s mime (`CompilerAPI.getCompiler`).
    #[must_use]
    pub fn compiler_for(&self, source: &Source) -> Option<&'a dyn SubCompiler> {
        self.compilers
            .iter()
            .copied()
            .find(|c| c.is_supported(&source.mime))
    }

    fn mark(&mut self, label: &str) {
        if self.config.benchmark_details > 0 {
            self.benchmark.mark(label);
        }
    }

    fn mark_source(&mut self, stage: Stage, source: &str) {
        if self.config.benchmark_details > 4 {
            let label = format!("{stage:?}:{source}");
            self.benchmark.mark(&label);
        }
    }

    /// Full `CompilerAPI.compile` skeleton → [`LinkInput`].
    pub fn compile(
        &mut self,
        roots: Vec<Source>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<LinkInput, CompileError> {
        self.errored_units.clear();
        let mut sources = roots;
        let mut units: Vec<CompilationUnit> = Vec::new();

        // Pre-compile extensions first (`CompilerAPI.java:1431-1437`).
        {
            let mut inputs = PreCompileInputs {
                sources: &mut sources,
                symbols,
                config: &self.config,
                compilers: &self.compilers,
                pre_link,
            };
            for extension in &self.extensions {
                extension.run(&mut inputs);
            }
        }

        let initial_sources: Vec<String> = sources.iter().map(|s| s.name.clone()).collect();
        pre_link.set_initial_sources(&initial_sources);
        self.mark("Start");
        self.mark("addVerticesToGraphs");
        self.mark("GetCommonBuiltInClassesTime");
        self.batch(&mut sources, &mut units, symbols, pre_link)?;
        self.mark("batch");

        // Messaging/include passes (`CompilerAPI.java:1537-1560`):
        // roots enter through the PreLink injection below; the
        // passes themselves have no Driver inputs.
        self.mark("getMessagingClasses");
        self.mark("GetIncludeClassesTime");
        self.mark("GetIncludeResourcesTime");

        // PreLink loop (`CompilerAPI.java:1591`).
        let mut rounds = 0_usize;
        loop {
            let more = pre_link.run(&mut sources, &mut units);
            self.mark("PreLinkTime");
            unit_setup::ensure_fresh_units(
                &sources,
                &mut units,
                &self.compilers,
                &mut self.errors,
            )?;
            self.batch(&mut sources, &mut units, symbols, pre_link)?;
            self.mark("batch");
            rounds += 1;
            if !more || rounds >= MAX_PRELINK_ROUNDS {
                break;
            }
        }
        pre_link.post_run(&mut units);

        // `getExtraSources` loop (`CompilerAPI.java:1627-1660`); converges at once.
        let mut extra_rounds = 0_usize;
        loop {
            extra_rounds += 1;
            let num_sources = sources.len();
            let extra_errors = bundles::get_extra_sources(&mut units, symbols);
            self.mark("GetExtraSourcesTime");
            // `getExtraSources` may produce errors. check them...
            // (`CompilerAPI.java:1640-1644`), before the loop's batch.
            if !extra_errors.is_empty() {
                let source = match &extra_errors[0] {
                    CompileError::ReportedDiagnostics { source, .. } => source.clone(),
                    _ => String::new(),
                };
                let combined = CompileError::ReportedDiagnostics {
                    source,
                    body: extra_errors.iter().map(ToString::to_string).collect(),
                    errors: extra_errors.len(),
                };
                self.errors.push(combined.clone());
                return Err(combined);
            }
            self.batch(&mut sources, &mut units, symbols, pre_link)?;
            self.mark("batch");
            if sources.len() == num_sources || extra_rounds >= MAX_EXTRA_SOURCE_ROUNDS {
                break;
            }
        }

        bundles::check_resource_bundles(&mut units, symbols);

        symbols.reuse();
        self.mark("Output");
        Ok(LinkInput { units })
    }

    /// `batch1` when conservative, else `batch2`.
    fn batch(
        &mut self,
        sources: &mut [Source],
        units: &mut Vec<CompilationUnit>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        self.registered_defs.clear();
        // Real `Source.size()` values for the ticket simulation's
        // budget (`CompilerAPI.java:1050-1062`); refreshed per batch
        // so PreLink-appended sources are covered.
        let sizes: Vec<(String, u32)> = sources
            .iter()
            .map(|s| (s.name.clone(), u32::try_from(s.size()).unwrap_or(u32::MAX)))
            .collect();
        pre_link.set_source_sizes(&sizes);
        self.external_classes_cache.invalidate();
        unit_setup::ensure_fresh_units(sources, units, &self.compilers, &mut self.errors)?;
        if self.config.conservative {
            self.batch1(sources, units, symbols, pre_link)
        } else {
            self.batch2(sources, units, symbols, pre_link)
        }
    }

    /// `batch1` (`-conservative`): stage barriers over all sources.
    fn batch1(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        for stage in Workflow::ORDER {
            // Phase-error breaks (`CompilerAPI.java:252-386`): a phase
            // completes for every source in the window (helpers record
            // per-item errors instead of aborting), then the loop
            // breaks before later phases and the resolve interleave.
            let phase_start = self.errors.len();
            // Slice 2/3a/4/5 barriers parallelize in batch1 (`*_parallel`).
            // Parse-cache on: parse barriers stay serial so the
            // per-unit gate in `run_stage` sees every unit.
            if stage == Stage::Parse1 && self.config.jobs > 1 && self.cache.is_none() {
                self.batch1_parse1(sources, units, symbols, pre_link)?;
            } else if stage == Stage::Preprocess && self.config.jobs > 1 {
                self.batch1_preprocess(sources, units, symbols, pre_link)?;
            } else if stage_parallel::is_parallel_stage(stage)
                && self.config.jobs > 1
                && self.cache.is_none()
            {
                self.batch1_stage(stage, sources, units, symbols, pre_link)?;
            } else {
                for s in sources {
                    let idx = unit_setup::unit_idx(units, &s.name);
                    // Workflow-bit guard (as in Java's stage functions): re-batch
                    // after PreLink / extra-source passes is a no-op for done units.
                    if units[idx].workflow.has(stage) {
                        continue;
                    }
                    if let Err(e) = self.run_stage(stage, s, units, idx, symbols, pre_link) {
                        self.record_unwrapped_error(e);
                        self.errored_units.insert(s.name.clone());
                    }
                }
            }
            // `if (!phase) break; if (tooManyErrors()...) break;` —
            // checked between phases, never mid-phase.
            if self.errors.len() > phase_start {
                Self::mark_done(units);
                return Err(self.errors[phase_start].clone());
            }
            if self.failed() {
                Self::mark_done(units);
                return Err(CompileError::TooManyErrors {
                    count: unit_setup::error_count(&self.errors),
                });
            }
            match stage {
                Stage::Parse1 => self.resolve_inheritance(sources, units, symbols),
                Stage::Analyze1 => self.resolve_namespace(units, symbols),
                Stage::Analyze2 => {
                    self.resolve_type(units, symbols);
                    self.resolve_expressions(units, symbols);
                }
                _ => {}
            }
        }
        Self::mark_done(units);
        Ok(())
    }

    fn run_stage(
        &mut self,
        stage: Stage,
        source: &Source,
        units: &mut [CompilationUnit],
        unit_idx: usize,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        let compiler = self
            .compiler_for(source)
            .ok_or(CompileError::NoCompilerForMime {
                source: source.name.clone(),
                mime: source.mime.clone(),
            })?;
        if stage == Stage::Generate {
            crate::unit::fill_extra_unit_context(units, unit_idx);
            unit_setup::fill_placeholders(units, unit_idx);
            self.external_classes_cache.fill(units, unit_idx);
            crate::implements::fill_implements_entry_ordinals(units);
            let generated_before: Vec<bool> = units
                .iter()
                .map(|unit| unit.workflow.has(Stage::Generate))
                .collect();
            crate::unit::mark_first_interface_dep(units, unit_idx, &generated_before);
            pre_link.assign_file_private_tickets(units, unit_idx, self.config.factor);
        } else {
            // Any non-generate stage may run parse/restore/record
            // mutations; drop the cached table provenance.
            self.external_classes_cache.invalidate();
        }
        // Parse-cache gate (slice 4), analyze gate (slice 5),
        // then generate gate (after fills).
        if self.parse_gate(stage, source, &mut units[unit_idx], symbols)
            || self.analyze_gate(stage, source, &mut units[unit_idx], symbols)
        {
            units[unit_idx].workflow.set(stage);
            self.mark_source(stage, &source.name);
            return Ok(());
        }
        let gate = self.cache_gate(stage, source, &mut units[unit_idx], symbols);
        if matches!(gate, Some(cache_hook::Gate::Hit)) {
            units[unit_idx].workflow.set(stage);
            self.mark_source(stage, &source.name);
            return Ok(());
        }
        let pending = match gate {
            Some(cache_hook::Gate::Miss(p)) => Some(p),
            _ => None,
        };
        let unit = &mut units[unit_idx];
        let step = |unit: &mut CompilationUnit, symbols: &mut SymbolTable| match stage {
            Stage::Preprocess => compiler.preprocess(source),
            Stage::Parse1 => compiler.parse1(source, unit, symbols),
            Stage::Parse2 => compiler.parse2(source, unit),
            Stage::Analyze1 => compiler.analyze(source, 1, unit, symbols),
            Stage::Analyze2 => compiler.analyze(source, 2, unit, symbols),
            Stage::Analyze3 => compiler.analyze(source, 3, unit, symbols),
            Stage::Analyze4 => compiler.analyze(source, 4, unit, symbols),
            Stage::Generate => compiler.generate(source, unit, symbols),
            Stage::Postprocess => compiler.postprocess(source, unit),
            // Driver-side steps need no sub-compiler call.
            Stage::ResolveInheritance
            | Stage::ResolveNamespace
            | Stage::ResolveType
            | Stage::ResolveExpression => Ok(()),
        };
        step(unit, symbols).map_err(|e| self.wrap_error(e, stage, source))?;
        if let Some(p) = &pending {
            cache_hook::store_after(&mut self.cache, p, &units[unit_idx]);
        }
        self.finish_parse(stage, &source.name, &units[unit_idx], symbols);
        self.finish_analyze_stage(stage, &source.name, &units[unit_idx]);
        units[unit_idx].workflow.set(stage);
        self.mark_source(stage, &source.name);
        Ok(())
    }

    /// Record a `run_stage` failure that bypassed `wrap_error`
    /// (only the pre-step `NoCompilerForMime` return does), so the
    /// phase-break checks keyed on `self.errors` growth see it.
    /// Step errors are already recorded by `wrap_error` itself.
    fn record_unwrapped_error(&mut self, e: CompileError) {
        if matches!(e, CompileError::NoCompilerForMime { .. }) {
            self.errors.push(e);
        }
    }

    fn wrap_error(&mut self, e: CompileError, stage: Stage, source: &Source) -> CompileError {
        let wrapped = match e {
            CompileError::SubCompilerFailed { message, kind, .. } => {
                CompileError::SubCompilerFailed {
                    stage,
                    source: source.name.clone(),
                    message,
                    kind,
                }
            }
            other => other,
        };
        self.errors.push(wrapped.clone());
        wrapped
    }

    fn mark_done(units: &mut [CompilationUnit]) {
        // `markDone` (`CompilerAPI.java:4406-4421`): `Done` only when
        // `isCompiled()` (bytecode available). The port's image is
        // `CompilationUnit::bytes`; units that never generated stay
        // un-done and eligible for the next batch, as in Java.
        for u in units.iter_mut() {
            if u.bytes.is_some() {
                u.workflow.mark_done();
            }
        }
    }
}
