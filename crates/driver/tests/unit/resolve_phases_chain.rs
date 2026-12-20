//! Resolve-phase cache/import-prune tests (split from `resolve_phases`).

use super::resolve_phases_harness::{
    PhaseFake, compile_one, compile_sources, dep_kinds, multi, seeded_symbols,
};
use flex_as3::adapters::AscAdapter;
use flex_driver::{Benchmark, Driver, NullBenchmark};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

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
    assert!(symbols.lookup_str("foo.Base").is_none());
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
        vec![flex_ids::QName::parse_any("foo.Base")]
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
        vec![flex_ids::QName::parse_any("nope.Missing")]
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
    symbols.define_str("foo.Base", base_path.to_string_lossy().as_ref());
    symbols.define_str("foo.Widget", "foo/Widget.as");
    symbols.define_str("mx.core.mx_internal", "framework.swc");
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
        unit.resolve_state.inheritance_history.contains(&(
            multi(&["foo"], "Base"),
            flex_ids::QName::parse_any("foo.Base")
        )),
        "inheritance promotion missing: {:?}",
        unit.resolve_state.inheritance_history
    );
    assert!(
        unit.resolve_state.namespace_history.contains(&(
            multi(&["mx.core"], "mx_internal"),
            flex_ids::QName::parse_any("mx.core.mx_internal")
        )),
        "namespace promotion missing: {:?}",
        unit.resolve_state.namespace_history
    );
    assert!(
        unit.resolve_state.type_history.contains(&(
            multi(&["foo"], "Widget"),
            flex_ids::QName::parse_any("foo.Widget")
        )),
        "type promotion missing: {:?}",
        unit.resolve_state.type_history
    );
    assert_eq!(
        symbols.is_multi_name_resolved(&multi(&["foo"], "Base")),
        Some(flex_ids::QName::parse_any("foo.Base"))
    );
}
