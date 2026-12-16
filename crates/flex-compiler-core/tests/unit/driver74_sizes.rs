//! FLEX-74 residue slice 2: ticket-simulation budget charges the
//! real `Source.size()` (`CompilerAPI.java:1050-1062`), threaded
//! from the driver per batch (`Driver::batch`).

use flex_compiler_core::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, DependencyPreLink, Driver,
    NoPreLink, NullBenchmark, Source, SourcePath, SubCompiler, SwcLibpath, SymbolTable, mime,
};

struct SizeFakeCompiler;

impl SubCompiler for SizeFakeCompiler {
    fn name(&self) -> &'static str {
        "size-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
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
        unit.add_definition(unit.source_name.clone());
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
        unit.bytes = Some(vec![0xAB]);
        Ok(())
    }
    fn postprocess(&self, _: &Source, _: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
}

/// First source's ticket over 150 independent roots whose inline
/// text is padded to `pad` bytes (the `Source.size()` the driver
/// threads into the ticket simulation).
fn first_ticket(pad: usize) -> Option<u32> {
    let fake = SizeFakeCompiler;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let roots: Vec<Source> = (0..150)
        .map(|i| Source::inline(format!("U{i}.as"), mime::AS, "x".repeat(pad.max(1))))
        .collect();
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    link.units
        .iter()
        .find(|unit| unit.source_name == "U0.as")
        .and_then(|unit| unit.file_private_ticket)
}

/// `calculateBudget` charges `size / factor` (`CompilerAPI.java:1050-1062`):
/// at factor 1000, 100_000-byte sources cost 100 each, so the
/// 100-unit budget admits one unit per budgeted wave and the first
/// source (scanned last) mints last; tiny sources admit the whole
/// wave at once and the first source mints first. The stand-in
/// size (1000) would give 100 in both cases.
#[test]
fn ticket_budget_uses_real_source_sizes() {
    assert_eq!(first_ticket(1), Some(0), "tiny sources: one wave");
    assert_eq!(
        first_ticket(100_000),
        Some(149),
        "100k sources: one per budgeted wave"
    );
}

/// The no-SWC fast path never assigns tickets (unchanged).
#[test]
fn ticket_sizes_unused_without_swc() {
    let fake = SizeFakeCompiler;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![&fake], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(
            vec![Source::inline("Main.as", mime::AS, "package {}")],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");
    assert_eq!(link.units[0].file_private_ticket, None);
}
