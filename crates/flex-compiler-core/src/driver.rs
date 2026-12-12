//! The `CompilerAPI.compile` driver: scheduling, dispatch, and link handoff.

use std::collections::HashSet;

use crate::{
    Benchmark, CompilationUnit, CompileConfig, CompileError, PreLink, Source, Stage, SubCompiler,
    SymbolTable, Workflow,
};

/// Ready-for-linker payload. Mirrors the `List<CompilationUnit>` handed to
/// `LinkerAPI.link(units, postLink, config)` after `PreLink` completes.
/// Real `flex-linker` consumes `bytes` + `definitions`/`dependencies`.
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
    pub errors: Vec<CompileError>,
    stop_requested: bool,
}

impl<'a> Driver<'a> {
    pub fn new(
        config: CompileConfig,
        compilers: Vec<&'a dyn SubCompiler>,
        benchmark: &'a mut dyn Benchmark,
    ) -> Self {
        Driver {
            config,
            compilers,
            benchmark,
            errors: Vec::new(),
            stop_requested: false,
        }
    }

    pub fn request_stop(&mut self) {
        self.stop_requested = true;
    }

    fn failed(&self) -> bool {
        self.stop_requested || self.errors.len() >= self.config.max_errors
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

    /// Full `CompilerAPI.compile` skeleton:
    /// file-spec/list roots → `batch` → include/extra passes →
    /// `PreLink` loop → extra-source loop → [`LinkInput`].
    pub fn compile(
        &mut self,
        roots: Vec<Source>,
        symbols: &mut SymbolTable,
        pre_link: &mut dyn PreLink,
    ) -> Result<LinkInput, CompileError> {
        let mut sources = roots;
        let mut units: Vec<CompilationUnit> = Vec::new();
        self.mark("Start");
        self.batch(&mut sources, &mut units, symbols)?;
        self.mark("batch");

        // `getMessagingClasses` / `getIncludeClasses` / `getIncludeResources`:
        // pull `--includes` and messaging-driven roots, then re-batch.
        // (Spike: resolvers for those live in flex-config/flex-swc; no-op here.)
        self.mark("getIncludeClasses");

        // PreLink loop (max 1000 iterations in Java; tiny cap here).
        let mut rounds = 0;
        loop {
            let more = pre_link.run(&mut sources, &mut units);
            self.mark("PreLinkTime");
            self.ensure_fresh_units(&sources, &mut units)?;
            self.batch(&mut sources, &mut units, symbols)?;
            self.mark("batch");
            rounds += 1;
            if !more || rounds > 8 {
                break;
            }
        }
        pre_link.post_run(&mut units);

        // `getExtraSources` loop: loader/licensing classes discovered from
        // unit metadata. Spike models one quiet fixpoint iteration.
        self.mark("GetExtraSourcesTime");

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
    ) -> Result<(), CompileError> {
        self.ensure_fresh_units(sources, units)?;
        if self.config.conservative {
            self.batch1(sources, units, symbols)
        } else {
            self.batch2(sources, units, symbols)
        }
    }

    /// Create a `CompilationUnit` for every source lacking one.
    fn ensure_fresh_units(
        &mut self,
        sources: &[Source],
        units: &mut Vec<CompilationUnit>,
    ) -> Result<(), CompileError> {
        let known: HashSet<String> = units.iter().map(|u| u.source_name.clone()).collect();
        for s in sources {
            if !known.contains(&s.name) {
                if self.compiler_for(s).is_none() {
                    // Record and bail like Java's error-count path.
                    self.errors.push(CompileError::NoCompilerForMime {
                        source: s.name.clone(),
                        mime: s.mime.clone(),
                    });
                    return Err(CompileError::NoCompilerForMime {
                        source: s.name.clone(),
                        mime: s.mime.clone(),
                    });
                }
                units.push(CompilationUnit::for_source(s));
            }
        }
        Ok(())
    }

    fn unit_index(units: &[CompilationUnit], name: &str) -> Option<usize> {
        units.iter().position(|u| u.source_name == name)
    }

    /// `ensure_fresh_units` creates a unit for every source before `batch`
    /// runs, so this lookup cannot fail in practice.
    #[allow(
        clippy::expect_used,
        reason = "ensure_fresh_units creates a unit for every source before batch runs"
    )]
    fn unit_idx(units: &[CompilationUnit], name: &str) -> usize {
        Self::unit_index(units, name).expect("unit ensured")
    }

    /// `batch1` (`-conservative`): stage barriers — every source finishes
    /// `preprocess` before any starts `parse1`, etc. New sources discovered
    /// mid-pass restart the outer sweep.
    fn batch1(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        for stage in Workflow::ORDER {
            for s in sources {
                if self.failed() {
                    return Err(CompileError::TooManyErrors {
                        count: self.errors.len(),
                    });
                }
                let idx = Self::unit_idx(units, &s.name);
                // Workflow-bit guard (as in Java's stage functions): re-batch
                // after PreLink / extra-source passes is a no-op for done units.
                if units[idx].workflow.has(stage) {
                    continue;
                }
                self.run_stage(stage, s, units, idx, symbols)?;
            }
            match stage {
                Stage::Parse1 => self.resolve_inheritance(sources, units, symbols),
                Stage::Analyze1 => self.resolve_namespace(sources, symbols),
                Stage::Analyze2 => self.resolve_type(units, symbols),
                _ => {}
            }
        }
        self.mark_done(units);
        Ok(())
    }

    /// `batch2` (default): dependency-driven — each ready source advances
    /// one stage per visit, releasing syntax trees early. Spike scheduler:
    /// round-robin over pending units until all `DONE` (topological order
    /// deferred to `flex-linker`'s `DependencyWalker` port).
    fn batch2(
        &mut self,
        sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        loop {
            let mut progressed = false;
            for s in sources {
                if self.failed() {
                    return Err(CompileError::TooManyErrors {
                        count: self.errors.len(),
                    });
                }
                let idx = Self::unit_idx(units, &s.name);
                if units[idx].workflow.is_done() {
                    continue;
                }
                let Some(next) = units[idx].workflow.next_pending() else {
                    units[idx].workflow.mark_done();
                    continue;
                };
                self.run_stage(next, s, units, idx, symbols)?;
                match next {
                    Stage::Parse1 => self.resolve_inheritance(sources, units, symbols),
                    Stage::Analyze1 => self.resolve_namespace(sources, symbols),
                    Stage::Analyze2 => self.resolve_type(units, symbols),
                    _ => {}
                }
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        self.mark_done(units);
        Ok(())
    }

    /// Forward-reference placeholders for one unit (see
    /// [`CompilationUnit::placeholders`]): non-main units' classes named
    /// by another unit's references keep placeholder package slots in the
    /// reference joint compile. Recomputed at `generate` time, when every
    /// ASC unit's parse-1 census (and any already-generated unit's
    /// generate-time census) is visible. A unit whose own census is not
    /// filled yet (MXML-family adapters fill it during `generate`) falls
    /// back to its `definitions` list.
    fn fill_placeholders(units: &mut [CompilationUnit], idx: usize) {
        if idx == 0 {
            return;
        }
        let defined: Vec<(String, String)> = if units[idx].defined_classes.is_empty() {
            units[idx]
                .definitions
                .iter()
                .filter(|def| !def.contains(':'))
                .map(|def| match def.rfind('.') {
                    Some(dot) => (def[..dot].to_string(), def[dot + 1..].to_string()),
                    None => (String::new(), def.clone()),
                })
                .collect()
        } else {
            units[idx].defined_classes.clone()
        };
        let mut holders = Vec::new();
        for (pkg, short) in &defined {
            let seen = units
                .iter()
                .enumerate()
                .any(|(j, other)| j != idx && other.referenced_names.contains(short));
            if seen {
                holders.push(if pkg.is_empty() {
                    short.clone()
                } else {
                    format!("{pkg}.{short}")
                });
            }
        }
        units[idx].placeholders = holders;
    }

    /// Cross-unit class table for one unit (every unit's census merged).
    fn fill_external_classes(units: &mut [CompilationUnit], idx: usize) {
        let rows: Vec<_> = units
            .iter()
            .flat_map(|u| u.class_census.iter().cloned())
            .collect();
        units[idx].external_classes = abc::emitter::ExternalClasses::from_censuses(rows);
    }

    fn run_stage(
        &mut self,
        stage: Stage,
        source: &Source,
        units: &mut [CompilationUnit],
        unit_idx: usize,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let compiler = self
            .compiler_for(source)
            .ok_or(CompileError::NoCompilerForMime {
                source: source.name.clone(),
                mime: source.mime.clone(),
            })?;
        if stage == Stage::Generate {
            Self::fill_placeholders(units, unit_idx);
            Self::fill_external_classes(units, unit_idx);
        }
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
        unit.workflow.set(stage);
        self.mark_source(stage, &source.name);
        Ok(())
    }

    fn wrap_error(&mut self, e: CompileError, stage: Stage, source: &Source) -> CompileError {
        let wrapped = match e {
            CompileError::SubCompilerFailed { message, .. } => CompileError::SubCompilerFailed {
                stage,
                source: source.name.clone(),
                message,
            },
            other => other,
        };
        self.errors.push(wrapped.clone());
        wrapped
    }

    fn resolve_inheritance(
        &mut self,
        _sources: &[Source],
        units: &mut [CompilationUnit],
        symbols: &mut SymbolTable,
    ) {
        // Java: `resolveInheritance` walks parse1 output to find base
        // classes, pulls them via SourceList/SourcePath/SWC, and extends
        // the inheritance graph. Spike: register definitions + stubs.
        for u in units {
            for def in u.definitions.clone() {
                symbols.define(&def, &u.source_name);
            }
        }
        crate::adapters::seed_factory_stubs(symbols);
        self.mark("resolveInheritance");
    }

    fn resolve_namespace(&mut self, _sources: &[Source], _symbols: &mut SymbolTable) {
        // Java: `resolveNamespace` after analyze1 (use-namespace wiring).
        self.mark("resolveNamespace");
    }

    fn resolve_type(&mut self, _units: &mut [CompilationUnit], _symbols: &mut SymbolTable) {
        // Java: `resolveType` (+ strict imports/expressions) after analyze2.
        if self.config.strict {
            self.mark("resolveImportStatements");
        }
        self.mark("resolveType");
    }

    fn mark_done(&mut self, units: &mut [CompilationUnit]) {
        for u in units.iter_mut() {
            u.workflow.mark_done();
        }
        self.mark("adjustQNames");
    }
}
