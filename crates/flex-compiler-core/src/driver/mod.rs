//! The `CompilerAPI.compile` driver: scheduling, dispatch, and link handoff.

mod bundles;
mod cache_hook;
pub mod next_source;
mod parse1_parallel;
mod resolve;
mod unit_setup;

use crate::{
    Benchmark, CompilationUnit, CompileConfig, CompileError, PreCompileExtension, PreCompileInputs,
    PreLink, Source, Stage, SubCompiler, SymbolTable, Workflow,
};

/// PreLink repetition cap (`count++ < 1000`, `CompilerAPI.java:1591`).
pub const MAX_PRELINK_ROUNDS: usize = 1000;

/// `getExtraSources` repetition cap (`while (++count < 1000)`,
/// `CompilerAPI.java:1628`).
pub const MAX_EXTRA_SOURCE_ROUNDS: usize = 1000;

/// Ready-for-linker payload (`LinkerAPI.link` input after `PreLink`).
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
/// The `CompilerAPI.compile` driver: owns scheduling (`batch1`/`batch2`),
/// dispatch, `PreLink` looping, extra-source looping, and link handoff.
pub struct Driver<'a> {
    pub config: CompileConfig,
    pub compilers: Vec<&'a dyn SubCompiler>,
    pub benchmark: &'a mut dyn Benchmark,
    /// `IPreCompileExtension` instances run before the first batch
    /// (`CompilerAPI.java:1431-1437`).
    pub extensions: Vec<&'a dyn PreCompileExtension>,
    pub errors: Vec<CompileError>,
    stop_requested: bool,
    /// Persistent per-unit cache (slice 1), when configured + openable.
    cache: Option<crate::PersistentCache>,
}

impl<'a> Driver<'a> {
    pub fn new(
        config: CompileConfig,
        compilers: Vec<&'a dyn SubCompiler>,
        benchmark: &'a mut dyn Benchmark,
    ) -> Self {
        Self::with_extensions(config, compilers, benchmark, Vec::new())
    }

    /// Registers pre-compile extensions that `CompilerAPI.compile` runs on
    /// the compile inputs before the first batch.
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
            stop_requested: false,
            cache,
        }
    }

    pub fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    fn failed(&self) -> bool {
        // `tooManyErrors()`: cumulative `errorCount() > max_errors`,
        // checked between batch stages (`CompilerAPI.java:4851-4853`).
        self.stop_requested || unit_setup::error_count(&self.errors) > self.config.max_errors
    }

    /// First compiler whose `is_supported(mime)` holds — mirrors
    /// `CompilerAPI.getCompiler` linear scan over the `WebTierAPI` array.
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
        let mut sources = roots;
        let mut units: Vec<CompilationUnit> = Vec::new();

        // `CompilerAPI.java:1431-1437`: gather the pre-compile extensions
        // and run each on the compile inputs before anything else. They
        // may grow `sources` (the Java `List<Source> sources` argument).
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
        self.batch(&mut sources, &mut units, symbols, pre_link)?;
        self.mark("batch");

        // `getMessagingClasses` / `getIncludeClasses` / `getIncludeResources`:
        // pull `--includes` and messaging-driven roots, then re-batch.
        // (Spike: resolvers for those live in flex-config/flex-swc; no-op here.)
        self.mark("getIncludeClasses");

        // PreLink loop: `while (runPrelink && count++ < 1000)`
        // (`CompilerAPI.java:1591`).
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

        // `getExtraSources` loop (`CompilerAPI.java:1627-1660`):
        // `while (++count < 1000) { getExtraSources(...); batch(...);
        // if (sources.size() == numSources) break; }`. The port's
        // per-unit pass adds no sources (see [`bundles::get_extra_sources`]),
        // so this converges on the first round; the batch re-run is
        // the identity for completed units.
        let mut extra_rounds = 0_usize;
        loop {
            extra_rounds += 1;
            let num_sources = sources.len();
            bundles::get_extra_sources(&mut units, symbols);
            self.mark("GetExtraSourcesTime");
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

    /// `batch`: `batch1` when `useFileSpec || conservative`, else `batch2`.
    /// Spike: roots always behave file-spec-like, so the flag alone decides.
    fn batch(
        &mut self,
        sources: &mut [Source],
        units: &mut Vec<CompilationUnit>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        unit_setup::ensure_fresh_units(sources, units, &self.compilers, &mut self.errors)?;
        if self.config.conservative {
            self.batch1(sources, units, symbols, pre_link)
        } else {
            self.batch2(sources, units, symbols, pre_link)
        }
    }

    /// `batch1` (`-conservative`): stage barriers — every source finishes
    /// `preprocess` before any starts `parse1`, etc. New sources discovered
    /// mid-pass restart the outer sweep.
    fn batch1(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<(), CompileError> {
        for stage in Workflow::ORDER {
            // Slice 2: the Parse1 barrier is the parallelizable
            // point in batch1 (see `parse1_parallel`); jobs=1 and
            // every other stage keep the exact serial loop below.
            if stage == Stage::Parse1 && self.config.jobs > 1 {
                self.batch1_parse1(sources, units, symbols, pre_link)?;
            } else {
                for s in sources {
                    if self.failed() {
                        return Err(CompileError::TooManyErrors {
                            count: unit_setup::error_count(&self.errors),
                        });
                    }
                    let idx = unit_setup::unit_idx(units, &s.name);
                    // Workflow-bit guard (as in Java's stage functions): re-batch
                    // after PreLink / extra-source passes is a no-op for done units.
                    if units[idx].workflow.has(stage) {
                        continue;
                    }
                    self.run_stage(stage, s, units, idx, symbols, pre_link)?;
                }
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
        self.mark_done(units);
        Ok(())
    }

    /// `batch2` (default): dependency-driven — each ready source advances
    /// one stage per visit, releasing syntax trees early. The ready set is
    /// `CompilerAPI.nextSource`'s 11 preference passes with the
    /// `maxBudget = 100` memory budget (`CompilerAPI.java:604-1046`);
    /// targets execute in forward order, as Java's `batch2` does after
    /// `nextSource` fills `bits`.
    fn batch2(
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
            for src_idx in targets {
                if self.failed() {
                    return Err(CompileError::TooManyErrors {
                        count: unit_setup::error_count(&self.errors),
                    });
                }
                let s = &sources[src_idx];
                // Pair source→unit by name, as Java does via
                // `s.getCompilationUnit()` (`CompilerAPI.java:634`): PreLink
                // may evict units (`units.retain`), so list positions of the
                // two collections can diverge.
                let idx = unit_setup::unit_idx(units, &s.name);
                let Some(next) = units[idx].workflow.next_pending() else {
                    continue;
                };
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
            }
        }
        self.mark_done(units);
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
            unit_setup::fill_external_classes(units, unit_idx);
            crate::implements::fill_implements_entry_ordinals(units);
            crate::unit::mark_first_interface_dep(units, unit_idx);
            pre_link.assign_file_private_tickets(units, unit_idx, self.config.factor);
        }
        // Persistent per-unit cache (slice 1): gate at generate
        // entry (after the fills above); a hit replays stored effects.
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
        units[unit_idx].workflow.set(stage);
        self.mark_source(stage, &source.name);
        Ok(())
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

    fn mark_done(&mut self, units: &mut [CompilationUnit]) {
        // `markDone` (`CompilerAPI.java:4406-4421`): a unit reaches
        // `Done` only when its source `isCompiled()`
        // (`Source.java:301-304`: unit present and bytecode
        // available, `CompilationUnit.java:477-480`). The port's
        // bytecode image is `CompilationUnit::bytes`, so units that
        // never generated stay un-done and remain eligible for the
        // next batch (Java `unitsReset` resets them the same way).
        for u in units.iter_mut() {
            if u.bytes.is_some() {
                u.workflow.mark_done();
            }
        }
        self.mark("adjustQNames");
    }
}
