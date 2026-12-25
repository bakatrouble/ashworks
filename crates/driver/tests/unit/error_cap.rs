//! Error-cap bookkeeping: a cap bail (`tooManyErrors`) and a
//! multi-failure settle both carry every recorded failure in
//! record order, so CLI layers surface each error individually
//! instead of collapsing them into a count.

use ash_driver::{Driver, NullBenchmark};
use ash_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, Stage,
    SubCompiler, SubCompilerFailureKind, SymbolTable, mime,
};

/// Stub compiler failing `parse1` for every unit with a
/// per-source message; every other stage succeeds.
struct FailAllParse1;

impl SubCompiler for FailAllParse1 {
    fn name(&self) -> &'static str {
        "fail-all"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Parse1,
            source: unit.source_name.clone(),
            message: format!("boom {}", unit.source_name),
            kind: SubCompilerFailureKind::Other,
            records: Vec::new(),
        })
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.generated.set_bytes(vec![0xAB]);
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
}

fn drive(count: usize, config: CompileConfig) -> CompileError {
    let compiler = FailAllParse1;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![&compiler as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots: Vec<Source> = (0..count)
        .map(|i| Source::inline(format!("S{i}.as"), mime::AS, ""))
        .collect();
    driver.compile(roots, &mut symbols, &mut pre).unwrap_err()
}

#[test]
fn cap_bail_carries_every_recorded_failure() {
    let error = drive(105, CompileConfig::default());
    let CompileError::TooManyErrors { count, errors } = &error else {
        panic!("expected cap bail, got {error:?}");
    };
    assert_eq!(*count, 101, "bail stops at the first count over 100");
    assert_eq!(errors.len(), *count);
    let last = errors.last().expect("recorded failures");
    assert!(last.to_string().contains("boom S100.as"), "{last}");
    let (via_accessor, recorded) = error.recorded_failures().expect("aggregate");
    assert_eq!(via_accessor, *count);
    assert_eq!(recorded.len(), errors.len());
}

#[test]
fn settle_carries_every_failure_under_the_cap() {
    let error = drive(3, CompileConfig::default());
    let CompileError::MultipleFailures { count, errors } = &error else {
        panic!("expected multi-failure settle, got {error:?}");
    };
    assert_eq!(*count, 3);
    assert_eq!(errors.len(), 3);
    for (index, entry) in errors.iter().enumerate() {
        assert!(
            entry.to_string().contains(&format!("boom S{index}.as")),
            "{entry}"
        );
    }
}

#[test]
fn lifted_cap_settles_with_every_failure() {
    let config = CompileConfig {
        max_errors: usize::MAX,
        ..CompileConfig::default()
    };
    let error = drive(105, config);
    let CompileError::MultipleFailures { count, errors } = &error else {
        panic!("expected lifted-cap settle, got {error:?}");
    };
    assert_eq!(*count, 105);
    assert_eq!(errors.len(), 105);
}

#[test]
fn single_failure_settles_verbatim() {
    let error = drive(1, CompileConfig::default());
    assert!(
        matches!(error, CompileError::SubCompilerFailed { .. }),
        "expected the lone failure verbatim, got {error:?}"
    );
    assert!(error.recorded_failures().is_none());
}
