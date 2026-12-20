//! Unit top-level definitions mirror `As3Compiler.transferDefinitions`
//! (`As3Compiler.java:1051-1096`): classes/interfaces, named package
//! functions, each `var`/`const` binding, and namespaces are recorded
//! as the unit's definitions (the port's `topLevelDefinitions`), which
//! `resolveInheritance` registers and the compc catalog writer emits
//! (`Swc.java:206-212`).

use flex_as3::adapters::AscAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

fn definitions_of(name: &str, text: &str) -> Vec<String> {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(
            vec![Source::inline(name, mime::AS, text)],
            &mut symbols,
            &mut pre,
        )
        .expect("compile");
    assert_eq!(link.units.len(), 1);
    link.units[0]
        .defs
        .definitions()
        .map(|q| q.to_string())
        .collect::<Vec<_>>()
}

#[test]
fn package_function_var_and_const_are_unit_definitions() {
    let cases: [(&str, &str, &[&str]); 4] = [
        (
            "topFn.as",
            "package probe { public function topFn(a:int):int { return a; } }",
            &["probe.topFn"],
        ),
        (
            "pkgVar.as",
            "package probe { public var pkgVar:int = 3; }",
            &["probe.pkgVar"],
        ),
        (
            "pkgConst.as",
            "package probe { public const pkgConst:int = 4; }",
            &["probe.pkgConst"],
        ),
        (
            "multi.as",
            "package probe { public var a:int = 1, b:int = 2; }",
            &["probe.a", "probe.b"],
        ),
    ];
    for (name, text, expected) in cases {
        let defs = definitions_of(name, text);
        assert_eq!(defs, expected, "{name}");
    }
}

#[test]
fn interface_and_namespace_stay_unit_definitions() {
    let defs = definitions_of(
        "IFace.as",
        "package probe { public interface IFace { function m():void; } }",
    );
    assert_eq!(defs, ["probe.IFace"]);
    let defs = definitions_of(
        "pkgNs.as",
        "package probe { public namespace pkgNs = \"urn:probe:ns\"; }",
    );
    assert_eq!(defs, ["probe.pkgNs"]);
}
