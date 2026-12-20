//! Driver interface-first-dependency marking (`interface_first_dep`):
//! the first interface-defining unit that gains an inheritance/
//! signature edge from an earlier-generated unit is marked.

use flex_as3::adapters::AscAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

#[test]
fn interface_first_dep_marks_first_depended_interface_only() {
    // Synthetic dep graph (generation order = source order): Impl
    // generates first and records `i` edges to IMid + IExtra at
    // analyze time. IExtra is the first interface-defining unit that
    // gains such an edge from an earlier-generated unit, so only it is
    // marked; IMid (later, also depended-on) and IBase (no incoming
    // `i`/`s` edge from an earlier-generated unit) are not.
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let input = driver
        .compile(
            vec![
                Source::inline(
                    "Impl.as",
                    mime::AS,
                    "package { public class Impl implements IMid, IExtra {\
                     public function base():String { return \"b\"; }\
                     public function getName():String { return \"n\"; }\
                     public function setName(s:String):void {}\
                     public function extra():int { return 1; } } }",
                ),
                Source::inline(
                    "IExtra.as",
                    mime::AS,
                    "package { public interface IExtra { function extra():int; } }",
                ),
                Source::inline(
                    "IMid.as",
                    mime::AS,
                    "package { public interface IMid extends IBase {\
                     function getName():String; function setName(s:String):void; } }",
                ),
                Source::inline(
                    "IBase.as",
                    mime::AS,
                    "package { public interface IBase { function base():String; } }",
                ),
            ],
            &mut symbols,
            &mut pre,
        )
        .expect("synthetic graph compiles");
    let marked: Vec<&str> = input
        .units
        .iter()
        .filter(|unit| unit.deps.interface_first_dep)
        .map(|unit| unit.source_name.as_str())
        .collect();
    assert_eq!(
        marked,
        vec!["IExtra.as"],
        "units: {:?}",
        input
            .units
            .iter()
            .map(|u| (&u.source_name, u.deps.interface_first_dep))
            .collect::<Vec<_>>()
    );
}
