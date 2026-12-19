//! Shared harness for driver resolve-phase tests.

//! drives the real `AscAdapter` harvest.

use flex_compiler_core::{
    Benchmark, CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver, MultiName,
    NoPreLink, NullBenchmark, Source, SubCompiler, SymbolTable, mime,
};

/// Fake sub-compiler standing in for the ASC adapter's transfer points.
#[derive(Default)]
pub(super) struct PhaseFake {
    /// Definitions recorded at parse1, by source name.
    pub(super) definitions: Vec<(String, String)>,
    pub(super) inheritance: Vec<MultiName>,
    pub(super) namespaces_p1: Vec<MultiName>,
    pub(super) namespaces_p2: Vec<MultiName>,
    pub(super) types_p2: Vec<MultiName>,
    /// Import statements recorded at analyze2 (strict transfer).
    pub(super) import_packages: Vec<String>,
    pub(super) import_definitions: Vec<String>,
    /// `(source, qname)`: drop `qname` from the symbol table when that
    /// source's parse1 runs (cache-shortcut proof).
    pub(super) remove_at_parse1: Option<(String, String)>,
}

impl SubCompiler for PhaseFake {
    fn name(&self) -> &'static str {
        "phase-fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == flex_compiler_core::mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        for (source, definition) in &self.definitions {
            if *source == unit.source_name {
                unit.defs
                    .add_top_level(flex_ids::QName::parse_any(&(definition.clone())));
            }
        }
        for name in &self.inheritance {
            unit.resolve_state.add_inheritance(name.clone());
        }
        if let Some((source, qname)) = &self.remove_at_parse1
            && *source == unit.source_name
        {
            symbols
                .definitions
                .remove(&flex_ids::QName::parse_any(qname));
        }
        Ok(())
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        match pass {
            1 => {
                for name in &self.namespaces_p1 {
                    unit.resolve_state.add_namespace(name.clone());
                }
            }
            2 => {
                for name in &self.types_p2 {
                    unit.resolve_state.add_type(name.clone());
                }
                for name in &self.namespaces_p2 {
                    unit.resolve_state.add_namespace(name.clone());
                }
                for package in &self.import_packages {
                    unit.resolve_state
                        .add_import_package(flex_ids::Symbol::intern(package));
                }
                for definition in &self.import_definitions {
                    unit.resolve_state
                        .add_import_definition(flex_ids::QName::parse_any(definition));
                }
            }
            _ => {}
        }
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

pub(super) fn multi(ns: &[&str], local: &str) -> MultiName {
    MultiName::new(
        ns.iter().map(|s| flex_ids::Symbol::intern(s)).collect(),
        flex_ids::Symbol::intern(local),
    )
}

pub(super) fn dep_kinds(unit: &CompilationUnit, qname: &str) -> Option<String> {
    unit.deps
        .list
        .iter()
        .position(|dep| dep.name == flex_ids::QName::parse_any(qname))
        .map(|index| unit.deps.list[index].kind.to_code_string())
}

pub(super) fn seeded_symbols() -> SymbolTable {
    let mut symbols = SymbolTable::default();
    symbols.define_str("foo.Base", "foo/Base.as");
    symbols.define_str("foo.Widget", "foo/Widget.as");
    symbols.define_str("mx.core.mx_internal", "framework.swc");
    symbols
}

pub(super) fn compile_one(
    fake: &PhaseFake,
    symbols: &mut SymbolTable,
    strict: bool,
) -> flex_compiler_core::LinkInput {
    compile_sources(
        fake,
        symbols,
        strict,
        vec![Source::new("Main.as", mime::AS, "test", 1)],
    )
}

pub(super) fn compile_sources(
    fake: &PhaseFake,
    symbols: &mut SymbolTable,
    strict: bool,
    roots: Vec<Source>,
) -> flex_compiler_core::LinkInput {
    let mut bench = NullBenchmark;
    let config = CompileConfig {
        strict,
        ..CompileConfig::default()
    };
    let compilers: Vec<&dyn SubCompiler> = vec![fake];
    let mut driver = Driver::new(config, compilers, &mut bench as &mut dyn Benchmark);
    let mut pre = NoPreLink;
    driver.compile(roots, symbols, &mut pre).expect("compile")
}
