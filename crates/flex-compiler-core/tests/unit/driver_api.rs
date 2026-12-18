//! Driver/batch completeness against Java's `CompilerAPI`: the
//! `calculateBudget`/`nextSource` target selection and the pre-compile
//! extension hook. All cases are synthetic and general — no fixture names,
//! path literals, or expected-output keys.

use std::sync::Arc;
use std::sync::Mutex;

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver, NoPreLink,
    PreCompileExtension, PreCompileInputs, PreLink, RecordingBenchmark, Source, Stage, SubCompiler,
    SymbolTable, mime,
};
use flex_compiler_core::{MAX_BUDGET, calculate_budget, select_targets};

fn unit_at(source: &Source, stages: &[Stage]) -> CompilationUnit {
    let mut unit = CompilationUnit::for_source(source);
    for stage in stages {
        unit.workflow.set(*stage);
    }
    unit
}

#[test]
fn budget_uses_java_mime_weights_and_factor() {
    // CompilerAPI.java:1050-1062 + CompilerConfiguration.java:1312.
    let mxml = Source::inline("D.mxml", mime::MXML, "x".repeat(2000));
    let actionscript = Source::inline("D.as", mime::AS, "x".repeat(2000));
    let css = Source::inline("D.css", mime::CSS, "x".repeat(2000));
    assert_eq!(calculate_budget(&mxml, 1000), 9.0);
    assert_eq!(calculate_budget(&actionscript, 1000), 2.0);
    assert_eq!(calculate_budget(&css, 1000), 0.0);
    // Halving the factor doubles the cost (the hidden `memory-usage-factor`).
    assert_eq!(calculate_budget(&actionscript, 500), 4.0);
    assert_eq!(MAX_BUDGET, 100.0);
}

#[test]
fn next_source_budget_defers_reverse_order_tail() {
    // CompilerAPI.java:991-1006: pass 11 scans sources in reverse, adding
    // budget per AS/MXML source and stopping once budget >= 100. The
    // reverse-order tail (index 0) is therefore deferred while the two
    // later sources are selected.
    let sources = vec![
        Source::inline("A.as", mime::AS, "a".repeat(1000)),
        Source::inline("Big.mxml", mime::MXML, "b".repeat(100_000)),
        Source::inline("B.as", mime::AS, "c".repeat(100)),
    ];
    let units: Vec<CompilationUnit> = sources
        .iter()
        .map(|s| unit_at(s, &[Stage::Preprocess]))
        .collect();
    assert_eq!(select_targets(&sources, &units, 1000), vec![1, 2]);
}

#[test]
fn next_source_preference_survives_exhausted_budget() {
    // Pass 9 (CompilerAPI.java:949-969) exhausts the budget on one large
    // AS source; pass 11 (`:991-1006`) is then skipped for a Parse1 source,
    // but pass 1 (`:801-817`) still selects a Generate source because it
    // never consumes budget.
    let sources = vec![
        Source::inline("Big.as", mime::AS, "x".repeat(1_000_000)),
        Source::inline("Pending.as", mime::AS, "y".repeat(10)),
        Source::inline("Ready.as", mime::AS, "z".repeat(10)),
    ];
    let units = vec![
        unit_at(
            &sources[0],
            &[
                Stage::Preprocess,
                Stage::Parse1,
                Stage::Parse2,
                Stage::Analyze1,
            ],
        ),
        unit_at(&sources[1], &[Stage::Preprocess]),
        unit_at(
            &sources[2],
            &[
                Stage::Preprocess,
                Stage::Parse1,
                Stage::Parse2,
                Stage::Analyze1,
                Stage::Analyze2,
                Stage::Analyze3,
                Stage::Analyze4,
            ],
        ),
    ];
    assert_eq!(select_targets(&sources, &units, 1000), vec![0, 2]);
}

#[test]
fn next_source_selects_abc_without_budget_and_postprocess() {
    // ABC passes 6-8 (CompilerAPI.java:891-947) add no budget; postprocess
    // is selected outside nextSource by CompilerAPI.java:570-577.
    let sources = vec![
        Source::inline("A.abc", mime::ABC, "x".repeat(500_000)),
        Source::inline("B.as", mime::AS, "x".repeat(10)),
        Source::inline("C.as", mime::AS, "x".repeat(10)),
    ];
    let units = vec![
        unit_at(
            &sources[0],
            &[Stage::Preprocess, Stage::Parse1, Stage::Parse2],
        ),
        unit_at(
            &sources[1],
            &[
                Stage::Preprocess,
                Stage::Parse1,
                Stage::Parse2,
                Stage::Analyze1,
                Stage::Analyze2,
                Stage::Analyze3,
                Stage::Analyze4,
                Stage::Generate,
            ],
        ),
        unit_at(
            &sources[2],
            &[
                Stage::Preprocess,
                Stage::Parse1,
                Stage::Parse2,
                Stage::Analyze1,
                Stage::Analyze2,
                Stage::Analyze3,
                Stage::Analyze4,
                Stage::Generate,
                Stage::Postprocess,
            ],
        ),
    ];
    // C is done; A (ABC parse1) and B (postprocess) are selected.
    assert_eq!(select_targets(&sources, &units, 1000), vec![0, 1]);
}

#[test]
fn next_source_pairs_units_by_name_not_position() {
    // Java pairs a source with its unit by reference
    // (`s.getCompilationUnit()`, CompilerAPI.java:634); PreLink may evict
    // units while keeping sources, so list positions can diverge. With
    // units reversed, positional pairing would select B (paired with A's
    // parse1-pending unit) instead of A.
    let sources = vec![
        Source::inline("A.as", mime::AS, "x".repeat(100)),
        Source::inline("B.as", mime::AS, "y".repeat(100)),
    ];
    let mut done_b = unit_at(&sources[1], &flex_compiler_core::Workflow::ORDER);
    done_b.workflow.mark_done();
    let units = vec![done_b, unit_at(&sources[0], &[Stage::Preprocess])];
    assert_eq!(select_targets(&sources, &units, 1000), vec![0]);
}

struct NoopCompiler {
    parse1_log: Arc<Mutex<Vec<String>>>,
}

impl SubCompiler for NoopCompiler {
    fn name(&self) -> &'static str {
        "noop"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS || mime == mime::MXML
    }
    fn preprocess(&self, _: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.parse1_log
            .lock()
            .unwrap()
            .push(unit.source_name.clone());
        unit.definitions.push(unit.source_name.clone());
        Ok(())
    }
    fn parse2(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _: &Source,
        _: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.bytes = Some(Vec::new());
        Ok(())
    }
    fn postprocess(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
}

/// CompilerAPI.java:1431-1437: extensions run at the top of `compile`,
/// before `set_initial_sources` and the first batch.
struct AddingExtension {
    added: Arc<Mutex<usize>>,
}

impl PreCompileExtension for AddingExtension {
    fn run(&self, inputs: &mut PreCompileInputs<'_>) {
        *self.added.lock().unwrap() += 1;
        inputs
            .sources
            .push(Source::inline("Injected.as", mime::AS, "package {}"));
    }
}

struct RecordingPreLink {
    initial: Arc<Mutex<Vec<String>>>,
}

impl PreLink for RecordingPreLink {
    fn run(&mut self, _: &mut Vec<Source>, _: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _: &mut Vec<CompilationUnit>) {}
    fn set_initial_sources(&mut self, sources: &[String]) {
        *self.initial.lock().unwrap() = sources.to_vec();
    }
}

#[test]
fn precompile_extensions_run_before_first_batch() {
    let compiler = NoopCompiler {
        parse1_log: Arc::new(Mutex::new(Vec::new())),
    };
    let mut bench = RecordingBenchmark::default();
    let added = Arc::new(Mutex::new(0));
    let extension = AddingExtension {
        added: added.clone(),
    };
    let mut driver = Driver::with_extensions(
        CompileConfig::default(),
        vec![&compiler as &dyn SubCompiler],
        &mut bench,
        vec![&extension as &dyn PreCompileExtension],
    );
    let initial = Arc::new(Mutex::new(Vec::new()));
    let mut pre = RecordingPreLink {
        initial: initial.clone(),
    };
    let mut symbols = SymbolTable::default();
    let link = driver
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");

    assert_eq!(*added.lock().unwrap(), 1, "extension must run exactly once");
    assert_eq!(
        *initial.lock().unwrap(),
        vec!["Main.as".to_string(), "Injected.as".to_string()],
        "extension-injected source must be visible before the first batch"
    );
    assert_eq!(link.unit_count(), 2);
    assert!(link.units.iter().all(|u| u.bytes.is_some()));
}

#[test]
fn batch2_budget_defers_first_source_parse1() {
    // Public-API view of the budget rule: pass 11 (CompilerAPI.java:991-1006)
    // selects sources in reverse until the budget is spent, so the large
    // middle MXML source and the trailing AS source parse before the first
    // source, whose parse1 is deferred by the exhausted budget.
    let parse1_log = Arc::new(Mutex::new(Vec::new()));
    let compiler = NoopCompiler {
        parse1_log: parse1_log.clone(),
    };
    let mut bench = RecordingBenchmark::default();
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&compiler as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(
            vec![
                Source::inline("A.as", mime::AS, "a".repeat(1000)),
                Source::inline("Big.mxml", mime::MXML, "b".repeat(100_000)),
                Source::inline("B.as", mime::AS, "c".repeat(100)),
            ],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");

    assert_eq!(
        *parse1_log.lock().unwrap(),
        vec![
            "Big.mxml".to_string(),
            "B.as".to_string(),
            "A.as".to_string()
        ]
    );
    assert_eq!(link.unit_count(), 3);
    assert!(link.units.iter().all(|u| u.bytes.is_some()));
}
