//! Driver resolve-phase tests (public API only).
//!
//! Synthetic proof that `resolveInheritance` / `resolveNamespace` /
//! `resolveType` (and strict `resolveImportStatements`) do genuine
//! MultiName work in the driver — promotion to kinded dependencies,
//! history filing, symbol-table cache/registration — instead of the
//! former mark-only stubs: on the stub driver every history below is
//! empty, no kinded dependency appears, and the MultiName cache stays
//! cold. The fake compiler records MultiNames at the same transfer
//! points the ASC adapter harvests them (parse1 inheritance, analyze1
//! namespaces, analyze2 types/namespaces/imports); one end-to-end test
//! drives the real `AscAdapter` harvest.

use flex_compiler_core::{
    AscAdapter, Benchmark, CompilationUnit, CompileConfig, CompileError, CompilerSlot, Driver,
    MultiName, NoPreLink, NullBenchmark, Source, SubCompiler, SymbolTable, mime,
};

/// Fake sub-compiler standing in for the ASC adapter's transfer points.
#[derive(Default)]
struct PhaseFake {
    /// Definitions recorded at parse1, by source name.
    definitions: Vec<(String, String)>,
    inheritance: Vec<MultiName>,
    namespaces_p1: Vec<MultiName>,
    namespaces_p2: Vec<MultiName>,
    types_p2: Vec<MultiName>,
    /// Import statements recorded at analyze2 (strict transfer).
    import_packages: Vec<String>,
    import_definitions: Vec<String>,
    /// `(source, qname)`: drop `qname` from the symbol table when that
    /// source's parse1 runs (cache-shortcut proof).
    remove_at_parse1: Option<(String, String)>,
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
                unit.add_definition(definition.clone());
            }
        }
        for name in &self.inheritance {
            unit.resolve_state.add_inheritance(name.clone());
        }
        if let Some((source, qname)) = &self.remove_at_parse1
            && *source == unit.source_name
        {
            symbols.definitions.remove(qname);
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
                    unit.resolve_state.add_import_package(package.clone());
                }
                for definition in &self.import_definitions {
                    unit.resolve_state.add_import_definition(definition.clone());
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
        unit.bytes = Some(vec![0xAB]);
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

fn multi(ns: &[&str], local: &str) -> MultiName {
    MultiName::new(
        ns.iter().map(ToString::to_string).collect(),
        local.to_string(),
    )
}

fn dep_kinds(unit: &CompilationUnit, qname: &str) -> Option<String> {
    unit.dependencies
        .iter()
        .position(|dep| dep == qname)
        .map(|index| unit.dependency_kinds[index].clone())
}

fn seeded_symbols() -> SymbolTable {
    let mut symbols = SymbolTable::default();
    symbols.define("foo.Base", "foo/Base.as");
    symbols.define("foo.Widget", "foo/Widget.as");
    symbols.define("mx.core.mx_internal", "framework.swc");
    symbols
}

fn compile_one(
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

fn compile_sources(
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

#[test]
fn resolve_phases_promote_multinames_to_kinded_dependencies() {
    let base = multi(&["foo"], "Base");
    let ns = multi(&["mx.core"], "mx_internal");
    let widget = multi(&["foo"], "Widget");
    let fake = PhaseFake {
        inheritance: vec![base.clone()],
        namespaces_p1: vec![ns.clone()],
        types_p2: vec![widget.clone()],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    // Promoted QNames join dependencies with their Java category codes.
    assert_eq!(dep_kinds(unit, "foo.Base").as_deref(), Some("i"));
    assert_eq!(dep_kinds(unit, "mx.core.mx_internal").as_deref(), Some("n"));
    assert_eq!(dep_kinds(unit, "foo.Widget").as_deref(), Some("s"));
    // Sets drain; histories file the promotions (incl. resolveType's
    // types loop and resolveNamespace's analyze1-time promotion).
    assert!(unit.resolve_state.inheritance.is_empty());
    assert!(unit.resolve_state.namespaces.is_empty());
    assert!(unit.resolve_state.types.is_empty());
    assert_eq!(
        unit.resolve_state.inheritance_history,
        vec![(base.clone(), "foo.Base".to_string())]
    );
    assert_eq!(
        unit.resolve_state.namespace_history,
        vec![(ns.clone(), "mx.core.mx_internal".to_string())]
    );
    assert_eq!(
        unit.resolve_state.type_history,
        vec![(widget.clone(), "foo.Widget".to_string())]
    );
    // Symbol-table effects: MultiName cache + QName registration.
    assert_eq!(
        symbols.is_multi_name_resolved(&base),
        Some("foo.Base".to_string())
    );
    assert_eq!(
        symbols.find_source_by_qname("foo", "Base").as_deref(),
        Some("foo/Base.as")
    );
}

#[test]
fn resolve_type_retries_namespaces_recorded_at_analyze2() {
    // A namespace MultiName first recorded at analyze2 cannot be
    // promoted by resolveNamespace (already ran); resolveType's second
    // loop (`CompilerAPI.java:3610-3659`) owns it.
    let fake = PhaseFake {
        namespaces_p2: vec![multi(&["mx.core"], "mx_internal")],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(dep_kinds(unit, "mx.core.mx_internal").as_deref(), Some("n"));
    assert_eq!(unit.resolve_state.namespace_history.len(), 1);
    assert!(unit.resolve_state.namespaces.is_empty());
}

#[test]
fn unresolved_multinames_stay_unresolved() {
    let missing = multi(&["nope"], "Missing");
    let fake = PhaseFake {
        inheritance: vec![missing.clone()],
        types_p2: vec![multi(&["nope"], "Missing")],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.inheritance, vec![missing.clone()]);
    assert_eq!(unit.resolve_state.types, vec![missing]);
    assert!(unit.resolve_state.inheritance_history.is_empty());
    assert!(dep_kinds(unit, "nope.Missing").is_none());
    assert!(
        symbols
            .is_multi_name_resolved(&multi(&["nope"], "Missing"))
            .is_none()
    );
}

#[test]
fn ambiguous_multiname_is_recorded_and_stays_unresolved() {
    let mut symbols = seeded_symbols();
    symbols.define("bar.Widget", "bar/Widget.as");
    let fake = PhaseFake {
        types_p2: vec![multi(&["foo", "bar"], "Widget")],
        ..PhaseFake::default()
    };
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.types.len(), 1);
    assert_eq!(
        unit.resolve_state.ambiguous,
        vec![(
            multi(&["foo", "bar"], "Widget"),
            "foo.Widget".to_string(),
            "bar.Widget".to_string()
        )]
    );
    assert!(dep_kinds(unit, "foo.Widget").is_none());
    assert!(dep_kinds(unit, "bar.Widget").is_none());
}

#[test]
fn multiname_cache_promotes_without_definition_lookup() {
    // A.as's parse1 promotion fills the cache; B.as's parse1 then drops
    // the definition, so only the `isMultiNameResolved` cache hit
    // (`CompilerAPI.java:3882-3889`) can promote B's identical MultiName.
    let base = multi(&["foo"], "Base");
    let fake = PhaseFake {
        inheritance: vec![base],
        remove_at_parse1: Some(("B.as".to_string(), "foo.Base".to_string())),
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_sources(
        &fake,
        &mut symbols,
        false,
        vec![
            Source::new("A.as", mime::AS, "test", 1),
            Source::new("B.as", mime::AS, "test", 2),
        ],
    );
    assert!(symbols.lookup("foo.Base").is_none());
    for unit in &link.units {
        assert_eq!(
            dep_kinds(unit, "foo.Base").as_deref(),
            Some("i"),
            "{} must promote via the cache",
            unit.source_name
        );
    }
}

#[test]
fn strict_resolve_import_statements_prunes_unseen_imports() {
    let fake = PhaseFake {
        import_packages: vec!["foo".to_string(), "nope".to_string()],
        import_definitions: vec!["foo.Base".to_string(), "nope.Missing".to_string()],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, true);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.import_packages, vec!["foo".to_string()]);
    assert_eq!(
        unit.resolve_state.import_definitions,
        vec!["foo.Base".to_string()]
    );
}

#[test]
fn non_strict_keeps_import_statements_unpruned() {
    let fake = PhaseFake {
        import_packages: vec!["nope".to_string()],
        import_definitions: vec!["nope.Missing".to_string()],
        ..PhaseFake::default()
    };
    let mut symbols = seeded_symbols();
    let link = compile_one(&fake, &mut symbols, false);
    let unit = &link.units[0];
    assert_eq!(unit.resolve_state.import_packages, vec!["nope".to_string()]);
    assert_eq!(
        unit.resolve_state.import_definitions,
        vec!["nope.Missing".to_string()]
    );
}

#[test]
fn asc_adapter_harvest_promotes_through_driver_phases() {
    // End-to-end: the real ASC adapter records MultiNames at parse1 /
    // analyze1 / analyze2; only the driver phases file histories and
    // fill the symbol-table cache.
    let dir = std::env::temp_dir().join(format!("flex-resolve-phases-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("foo")).unwrap();
    std::fs::create_dir_all(dir.join("app")).unwrap();
    let base_path = dir.join("foo/Base.as");
    std::fs::write(
        &base_path,
        "package foo {\npublic class Base {\npublic function Base() {}\n}\n}\n",
    )
    .unwrap();
    let main_path = dir.join("app/Main.as");
    std::fs::write(
        &main_path,
        "package app {\n\
         import foo.Base;\n\
         import foo.Widget;\n\
         import mx.core.mx_internal;\n\
         public class Main extends Base {\n\
         public var w:Widget;\n\
         public function run():void { use namespace mx_internal; }\n\
         }\n}\n",
    )
    .unwrap();

    let adapter = AscAdapter::default();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&adapter as &dyn SubCompiler],
        &mut bench as &mut dyn Benchmark,
    );
    let mut symbols = SymbolTable::default();
    symbols.define("foo.Base", base_path.to_string_lossy().as_ref());
    symbols.define("foo.Widget", "foo/Widget.as");
    symbols.define("mx.core.mx_internal", "framework.swc");
    let mut pre = NoPreLink;
    let link = driver
        .compile(
            vec![Source::file(&main_path, mime::AS)],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");
    let unit = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("Main.as"))
        .expect("main unit");
    // Driver-phase effects (histories + cache), not adapter dep harvest:
    assert!(
        unit.resolve_state
            .inheritance_history
            .contains(&(multi(&["foo"], "Base"), "foo.Base".to_string())),
        "inheritance promotion missing: {:?}",
        unit.resolve_state.inheritance_history
    );
    assert!(
        unit.resolve_state.namespace_history.contains(&(
            multi(&["mx.core"], "mx_internal"),
            "mx.core.mx_internal".to_string()
        )),
        "namespace promotion missing: {:?}",
        unit.resolve_state.namespace_history
    );
    assert!(
        unit.resolve_state
            .type_history
            .contains(&(multi(&["foo"], "Widget"), "foo.Widget".to_string())),
        "type promotion missing: {:?}",
        unit.resolve_state.type_history
    );
    assert_eq!(
        symbols.is_multi_name_resolved(&multi(&["foo"], "Base")),
        Some("foo.Base".to_string())
    );
}
