//! Driver scheduling tests (public API only).
//!
//! Covers dispatch order, `batch1`/`batch2` stage order, PreLink injection, failure propagation, the incremental cache, and benchmark marks — all through `Driver::compile`.

use std::sync::{Arc, Mutex};

use ash_driver::{
    Benchmark, Driver, Freshness, IncrementalCache, NullBenchmark, RecordingBenchmark,
};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, PreLink, Source, Stage,
    SubCompiler, SymbolTable, mime,
};

/// Fake sub-compiler recording every phase call. Stands in for the real asc/mxml/css/swc compilers, which are NOT implemented here.
struct FakeCompiler {
    slot: CompilerSlot,
    mimes: Vec<String>,
    log: Arc<Mutex<Vec<String>>>,
    fail: Mutex<Option<(Stage, String)>>,
}

impl FakeCompiler {
    fn new(slot: CompilerSlot, mime: &str) -> (Self, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        (
            FakeCompiler {
                slot,
                mimes: vec![mime.to_string()],
                log: log.clone(),
                fail: Mutex::new(None),
            },
            log,
        )
    }
    fn record(&self, stage: Stage, unit_or_source: &str) {
        self.log
            .lock()
            .unwrap()
            .push(format!("{stage:?}:{unit_or_source}"));
    }

    fn maybe_fail(&self, stage: Stage, name: &str) -> Result<(), CompileError> {
        if self
            .fail
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|(s, n)| *s == stage && *n == name)
        {
            return Err(CompileError::SubCompilerFailed {
                stage,
                source: name.to_string(),
                message: "injected failure".into(),
                kind: ash_resolve::SubCompilerFailureKind::Other,
                records: Vec::new(),
            });
        }
        Ok(())
    }
}

impl SubCompiler for FakeCompiler {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn slot(&self) -> CompilerSlot {
        self.slot
    }
    fn is_supported(&self, mime: &str) -> bool {
        self.mimes.iter().any(|m| m == mime)
    }
    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        self.maybe_fail(Stage::Preprocess, &source.name)?;
        self.record(Stage::Preprocess, &source.name);
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.maybe_fail(Stage::Parse1, &unit.source_name)?;
        let name = unit.source_name.clone();
        self.record(Stage::Parse1, &name);
        unit.defs
            .add_top_level(ash_ids::QName::parse_any(&format!("QName({name})")));
        Ok(())
    }
    fn parse2(&self, _source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        self.maybe_fail(Stage::Parse2, &unit.source_name)?;
        let name = unit.source_name.clone();
        self.record(Stage::Parse2, &name);
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = match pass {
            1 => Stage::Analyze1,
            2 => Stage::Analyze2,
            3 => Stage::Analyze3,
            _ => Stage::Analyze4,
        };
        self.maybe_fail(stage, &unit.source_name)?;
        let name = unit.source_name.clone();
        self.record(stage, &name);
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.maybe_fail(Stage::Generate, &unit.source_name)?;
        let name = unit.source_name.clone();
        self.record(Stage::Generate, &name);
        unit.generated.set_bytes(vec![0xAB, 0xCD]);
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        self.maybe_fail(Stage::Postprocess, &unit.source_name)?;
        let name = unit.source_name.clone();
        self.record(Stage::Postprocess, &name);
        Ok(())
    }
}

fn driver_with<'a>(
    config: CompileConfig,
    compilers: Vec<&'a dyn SubCompiler>,
    benchmark: &'a mut dyn Benchmark,
) -> Driver<'a> {
    Driver::new(config, compilers, benchmark)
}

#[test]
fn dispatch_first_supported_wins() {
    let (first, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    let (second, _) = FakeCompiler::new(CompilerSlot::Mxml, mime::AS);
    let mut bench = NullBenchmark;
    let driver = driver_with(CompileConfig::default(), vec![&first, &second], &mut bench);
    let source = Source::new("Foo.as", mime::AS, "test", 1);
    let found = driver.compiler_for(&source).expect("compiler");
    assert_eq!(found.slot(), CompilerSlot::Asc);
}

#[test]
fn dispatch_unknown_mime_errors() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    let mut bench = NullBenchmark;
    let mut driver = driver_with(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::new("Style.css", mime::CSS, "test", 1)];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    assert_eq!(
        err,
        CompileError::NoCompilerForMime {
            source: "Style.css".into(),
            mime: mime::CSS.into(),
        }
    );
}

#[test]
fn batch1_runs_full_stage_order_per_source() {
    let (fake, log) = FakeCompiler::new(CompilerSlot::Mxml, mime::MXML);
    let mut bench = NullBenchmark;
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let mut driver = driver_with(config, vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::root("Main.mxml", mime::MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(link.unit_count(), 1);
    assert!(link.units[0].workflow.is_done());
    assert!(link.units[0].generated.bytes().is_some());
    let borrowed = log.lock().unwrap();
    let kinds: Vec<&str> = borrowed
        .iter()
        .map(|e| e.split(':').next().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec![
            "Preprocess",
            "Parse1",
            "Parse2",
            "Analyze1",
            "Analyze2",
            "Analyze3",
            "Analyze4",
            "Generate",
            "Postprocess",
        ]
    );
}

#[test]
fn batch2_converges_and_registers_definitions() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    let mut bench = NullBenchmark;
    let mut driver = driver_with(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![
        Source::new("A.as", mime::AS, "test", 1),
        Source::new("B.as", mime::AS, "test", 2),
    ];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(link.unit_count(), 2);
    assert!(link.units.iter().all(|u| u.workflow.is_done()));
    assert_eq!(
        symbols.lookup_str("QName(A.as)"),
        Some(ash_ids::Symbol::intern("A.as"))
    );
    assert_eq!(
        symbols.lookup_str("QName(B.as)"),
        Some(ash_ids::Symbol::intern("B.as"))
    );
}

struct InjectingPreLink {
    injected: bool,
    pub post_runs: usize,
}

impl PreLink for InjectingPreLink {
    fn run(&mut self, sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        if self.injected {
            return false;
        }
        self.injected = true;
        sources.push(Source::new("Mixin.as", mime::AS, "PreLink", 9));
        true
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {
        self.post_runs += 1;
    }
}

#[test]
fn prelink_injected_sources_are_compiled_before_handoff() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    let mut bench = NullBenchmark;
    let mut driver = driver_with(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = InjectingPreLink {
        injected: false,
        post_runs: 0,
    };
    let roots = vec![Source::root("Main.as", mime::AS)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    assert_eq!(pre.post_runs, 1);
    assert_eq!(link.unit_count(), 2);
    assert!(link.units.iter().all(|u| u.generated.bytes().is_some()));
}

#[test]
fn subcompiler_failure_aborts_with_stage() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Css, mime::CSS);
    *fake.fail.lock().unwrap() = Some((Stage::Generate, "Theme.css".to_string()));
    let mut bench = NullBenchmark;
    let mut driver = driver_with(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::new("Theme.css", mime::CSS, "test", 1)];
    let err = driver.compile(roots, &mut symbols, &mut pre).unwrap_err();
    assert!(matches!(
        err,
        CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            ..
        }
    ));
}

#[test]
fn incremental_cache_classifies_freshness() {
    let mut cache = IncrementalCache::new();
    let source = Source::new("A.as", mime::AS, "test", 10);
    assert_eq!(cache.check(&source, 1), Freshness::Updated);
    cache.remember(&source, 1);
    assert_eq!(cache.check(&source, 1), Freshness::Fresh);
    let edited_same_sig = Source::new("A.as", mime::AS, "test", 11);
    assert_eq!(
        cache.check(&edited_same_sig, 1),
        Freshness::UpdatedStableSignature
    );
    assert_eq!(cache.check(&edited_same_sig, 2), Freshness::Updated);
}

#[test]
fn benchmark_marks_fire_only_when_enabled() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    // Disabled: no marks.
    let mut quiet = RecordingBenchmark::default();
    {
        let mut driver = driver_with(CompileConfig::default(), vec![&fake], &mut quiet);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        driver
            .compile(
                vec![Source::root("Main.as", mime::AS)],
                &mut symbols,
                &mut pre,
            )
            .expect("compile");
    }
    assert!(quiet.marks.is_empty());
    // Enabled (details > 4): coarse + per-source marks.
    let mut loud = RecordingBenchmark::default();
    {
        let config = CompileConfig {
            benchmark_details: 5,
            ..CompileConfig::default()
        };
        let mut driver = driver_with(config, vec![&fake], &mut loud);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        driver
            .compile(
                vec![Source::root("Main.as", mime::AS)],
                &mut symbols,
                &mut pre,
            )
            .expect("compile");
    }
    assert!(loud.marks.contains(&"Start".to_string()));
    assert!(loud.marks.contains(&"batch".to_string()));
    assert!(loud.marks.iter().any(|m| m.starts_with("Generate:")));
}

/// Coarse marks follow the Java `compile` sequence (`CompilerAPI.java:1464-1671`);
/// `adjustQNames` (never benchmarked in Java) is not marked.
#[test]
fn benchmark_coarse_marks_follow_java_compile_sequence() {
    let (fake, _) = FakeCompiler::new(CompilerSlot::Asc, mime::AS);
    let mut bench = RecordingBenchmark::default();
    {
        let config = CompileConfig {
            benchmark_details: 1,
            ..CompileConfig::default()
        };
        let mut driver = driver_with(config, vec![&fake], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        driver
            .compile(
                vec![Source::root("Main.as", mime::AS)],
                &mut symbols,
                &mut pre,
            )
            .expect("compile");
    }
    let expected = [
        "Start",
        "addVerticesToGraphs",
        "GetCommonBuiltInClassesTime",
        "batch",
        "getMessagingClasses",
        "GetIncludeClassesTime",
        "GetIncludeResourcesTime",
        "PreLinkTime",
        "batch",
        "GetExtraSourcesTime",
        "batch",
        "Output",
    ];
    let mut rest = expected.iter();
    let mut next = rest.next();
    for mark in &bench.marks {
        if next.is_some_and(|want| mark == want) {
            next = rest.next();
        }
    }
    assert!(next.is_none(), "marks out of Java order: {:?}", bench.marks);
    assert!(!bench.marks.iter().any(|m| m == "getIncludeClasses"));
    assert!(!bench.marks.iter().any(|m| m == "adjustQNames"));
}
