//!  residue: per-phase error-break semantics of the
//! batch loops on every path (`CompilerAPI.java:252-386` batch1
//! phase breaks, `:395-600` batch2 continue-until-cap), serial and
//! parallel-dispatch identical.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;

use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, GeneratedKind, NoPreLink, Source,
    Stage, SubCompiler, SubCompilerFailureKind, SymbolTable, UnitEmbedClass, mime,
};

/// Fake compiler recording every phase call and failing the
/// configured `(stage, source)` pairs.
struct FailFake {
    log: Arc<Mutex<Vec<String>>>,
    fails: HashSet<(Stage, String)>,
    /// Record an `app.Gadget` embed class at every `generate`
    /// (the `addGeneratedSources` drain probe).
    embed: bool,
}

impl FailFake {
    fn record(&self, stage: Stage, source: &Source) -> Result<(), CompileError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("{stage:?}:{}", source.name));
        if self.fails.contains(&(stage, source.name.clone())) {
            return Err(CompileError::SubCompilerFailed {
                stage,
                source: source.name.clone(),
                message: "injected failure".into(),
                kind: SubCompilerFailureKind::Other,
                records: Vec::new(),
            });
        }
        Ok(())
    }
}

impl SubCompiler for FailFake {
    fn name(&self) -> &'static str {
        "fail-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        self.record(Stage::Preprocess, source)
    }
    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.record(Stage::Parse1, source)?;
        unit.defs
            .add_top_level(ash_ids::QName::parse_any(&(source.name.clone())));
        Ok(())
    }
    fn parse2(&self, source: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        self.record(Stage::Parse2, source)
    }
    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        _: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = [
            Stage::Analyze1,
            Stage::Analyze2,
            Stage::Analyze3,
            Stage::Analyze4,
        ][(pass.max(1) - 1) as usize];
        self.record(stage, source)
    }
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        self.record(Stage::Generate, source)?;
        unit.generated.set_bytes(vec![0xAB]);
        if self.embed {
            unit.assets.embed_classes.push(UnitEmbedClass {
                qname: ash_ids::QName::parse_any("app.Gadget"),
                code: "package app { public class Gadget {} }".to_string(),
                kind: GeneratedKind::EmbedAsset,
            });
        }
        Ok(())
    }
    fn postprocess(&self, source: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        self.record(Stage::Postprocess, source)
    }
}

fn run(
    config: CompileConfig,
    jobs: usize,
    fails: &[(&str, Stage)],
    names: &[&str],
) -> (
    Result<ash_driver::LinkInput, CompileError>,
    Vec<String>,
    Vec<CompileError>,
) {
    run_embed(config, jobs, fails, names, false)
}

fn run_embed(
    mut config: CompileConfig,
    jobs: usize,
    fails: &[(&str, Stage)],
    names: &[&str],
    embed: bool,
) -> (
    Result<ash_driver::LinkInput, CompileError>,
    Vec<String>,
    Vec<CompileError>,
) {
    config.jobs = jobs;
    let log = Arc::new(Mutex::new(Vec::new()));
    let fake = FailFake {
        log: log.clone(),
        fails: fails
            .iter()
            .map(|(name, stage)| ((*stage), (*name).to_string()))
            .collect(),
        embed,
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = names
        .iter()
        .map(|name| Source::inline(*name, mime::AS, "package {}"))
        .collect();
    let result = driver.compile(roots, &mut symbols, &mut pre);
    let errors = driver.errors.clone();
    (result, log.lock().unwrap().clone(), errors)
}

fn count(log: &[String], needle: &str) -> usize {
    log.iter().filter(|entry| *entry == needle).count()
}

fn batch2_case(jobs: usize) {
    let (result, log, errors) = run(
        CompileConfig::default(),
        jobs,
        &[("Bad.as", Stage::Parse1)],
        &["Bad.as", "Good.as"],
    );
    assert!(matches!(
        &result,
        Err(CompileError::SubCompilerFailed { stage: Stage::Parse1, source, .. }) if source == "Bad.as"
    ));
    assert_eq!(
        count(&log, "Parse1:Bad.as"),
        1,
        "failed unit not retried: {log:?}"
    );
    assert!(
        !log.iter().any(|e| e == "Parse2:Bad.as"),
        "failed unit stalls: {log:?}"
    );
    assert_eq!(
        count(&log, "Generate:Good.as"),
        1,
        "peer completes: {log:?}"
    );
    assert_eq!(
        count(&log, "Postprocess:Good.as"),
        1,
        "peer completes: {log:?}"
    );
    assert_eq!(errors.len(), 1);
}

/// batch2 (`CompilerAPI.java:445-595`): a unit's stage error does
/// not abort the wave — peers complete every stage, the failed
/// unit never advances (and is not retried), and the first error
/// surfaces after the waves settle. Identical at jobs=1 and 4.
#[test]
fn batch2_error_continues_peers_and_stalls_failed_unit() {
    batch2_case(1);
    batch2_case(4);
}

/// batch2 with two failing units: both errors are recorded (the
/// wave does not stop at the first), the peer still completes,
/// and the returned error is the first recorded.
#[test]
fn batch2_collects_errors_from_every_failing_unit() {
    let (result, log, errors) = run(
        CompileConfig::default(),
        1,
        &[("Bad1.as", Stage::Parse1), ("Bad2.as", Stage::Parse1)],
        &["Bad1.as", "Bad2.as", "Good.as"],
    );
    assert!(result.is_err());
    let sources: Vec<&str> = errors
        .iter()
        .map(|e| match e {
            CompileError::SubCompilerFailed { source, .. } => source.as_str(),
            other => panic!("unexpected error: {other}"),
        })
        .collect();
    assert_eq!(
        sources,
        vec!["Bad1.as", "Bad2.as"],
        "all phase errors recorded"
    );
    assert_eq!(
        count(&log, "Generate:Good.as"),
        1,
        "peer completes: {log:?}"
    );
}

fn batch1_case(jobs: usize) {
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let (result, log, _) = run(
        config,
        jobs,
        &[("Bad.as", Stage::Parse1)],
        &["Bad.as", "Good.as"],
    );
    assert!(matches!(
        &result,
        Err(CompileError::SubCompilerFailed { stage: Stage::Parse1, source, .. }) if source == "Bad.as"
    ));
    assert_eq!(count(&log, "Parse1:Good.as"), 1, "phase completes: {log:?}");
    assert!(
        !log.iter().any(|e| e.starts_with("Analyze1:")),
        "later phases stop after the break: {log:?}"
    );
    assert!(!log.iter().any(|e| e.starts_with("Generate:")), "{log:?}");
}

/// batch1 (`CompilerAPI.java:252-386`): a failing phase completes
/// for the whole window (peer parse1 still runs), then the loop
/// breaks — later phases never run for anyone. Identical at
/// jobs=1 and 4.
#[test]
fn batch1_completes_failing_phase_then_breaks() {
    batch1_case(1);
    batch1_case(4);
}

/// `addGeneratedSources` (`CompilerAPI.java:558` batch2 drain):
/// an embed class recorded at `Main`'s generate joins the same
/// batch under `NoPreLink` (only the driver drain can stage it)
/// and compiles through every stage.
#[test]
fn batch2_generated_sources_join_same_batch() {
    let (result, log, _) = run_embed(CompileConfig::default(), 1, &[], &["Main.as"], true);
    let link = result.expect("compile");
    let gadget = link
        .units
        .iter()
        .find(|unit| unit.source_name == "app/Gadget.as")
        .expect("drained embed unit staged");
    assert!(gadget.workflow.is_done() && gadget.generated.bytes().is_some());
    for stage in ["Preprocess", "Parse1", "Generate", "Postprocess"] {
        assert_eq!(
            count(&log, &format!("{stage}:app/Gadget.as")),
            1,
            "gadget {stage}: {log:?}"
        );
    }
}

/// batch1 window restart (`CompilerAPI.java:380` drain): the
/// embed unit appended after postprocess re-enters at the window
/// head (preprocess/parse1), not at the tail stages.
#[test]
fn batch1_generated_sources_join_via_window_restart() {
    let config = CompileConfig {
        conservative: true,
        ..CompileConfig::default()
    };
    let (result, log, _) = run_embed(config, 1, &[], &["Main.as"], true);
    let link = result.expect("compile");
    assert!(link.units.iter().any(|u| u.source_name == "app/Gadget.as"));
    for stage in [
        "Preprocess",
        "Parse1",
        "Analyze1",
        "Generate",
        "Postprocess",
    ] {
        assert_eq!(
            count(&log, &format!("{stage}:app/Gadget.as")),
            1,
            "gadget {stage} after window restart: {log:?}"
        );
    }
}

/// Two hosts recording the same embed class drain it once
/// (`igraph.containsVertex` guard, `CompilerAPI.java:3522`).
#[test]
fn generated_source_drained_once_for_two_hosts() {
    let (result, _, _) = run_embed(
        CompileConfig::default(),
        1,
        &[],
        &["Main.as", "Other.as"],
        true,
    );
    let link = result.expect("compile");
    assert_eq!(
        link.units
            .iter()
            .filter(|u| u.source_name == "app/Gadget.as")
            .count(),
        1,
        "units: {:?}",
        link.units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
}
