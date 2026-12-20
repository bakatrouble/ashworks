//!  (R2 determinism invariant): a fabricated-style
//! multi-unit program compiled at `jobs=1` (pool of one worker,
//! per the parallel-seams rule) and at `jobs=4` must produce the
//! same result, the same diagnostics, and normalized-ABC-identical
//! generated units (the `golden_harness::abc_canon` compare the
//! fabricated corpus uses, so pool renumbering alone does not
//! register). Raw unit bytes are asserted too: self-vs-self at
//! two job counts should be byte-identical when no stage's
//! encounter order leaks into emission.

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

struct Outcome {
    result: String,
    units: Vec<(String, Option<String>)>,
    raw_units: Vec<(String, Option<Vec<u8>>)>,
    errors: Vec<String>,
}

fn compile_jobs(jobs: usize, conservative: bool, specs: &[(&str, String)]) -> Outcome {
    let asc = AscAdapter::new().with_strict(false);
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut symbols = SymbolTable::default();
    let (result, units, raw_units, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let roots: Vec<Source> = specs
            .iter()
            .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
            .collect();
        let compiled = driver.compile(roots, &mut symbols, &mut pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        match compiled {
            Ok(link) => {
                let units = link
                    .units
                    .iter()
                    .map(|unit| {
                        let sha = unit.generated.bytes().map(|bytes| {
                            golden_harness::abc_canon::abc_sha256(bytes)
                                .expect("generated unit is parseable ABC")
                        });
                        (unit.source_name.clone(), sha)
                    })
                    .collect();
                let raw_units = link
                    .units
                    .iter()
                    .map(|unit| {
                        (
                            unit.source_name.clone(),
                            unit.generated.bytes().map(<[u8]>::to_vec),
                        )
                    })
                    .collect();
                ("Ok".to_string(), units, raw_units, errors)
            }
            Err(e) => (format!("Err({e})"), Vec::new(), Vec::new(), errors),
        }
    };
    Outcome {
        result,
        units,
        raw_units,
        errors,
    }
}

fn multi_unit_specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Alpha.as",
            "package pkg { public class Alpha { public var x:int; [Bindable] public var label:String; \
             public function run():int { return x; } \
             public function get doubled():int { return x * 2; } \
             public function set doubled(v:int):void { x = v; } } }"
                .to_string(),
        ),
        (
            "pkg/Beta.as",
            "package pkg { public class Beta extends Alpha { public var other:Alpha; \
             public function go():Alpha { return other; } } }"
                .to_string(),
        ),
        (
            "pkg/Gamma.as",
            "package pkg { import pkg.Alpha; [Event(name=\"go\", type=\"pkg.Alpha\")] \
             public class Gamma { public var a:Alpha; public var many:Vector.<Alpha>; } }"
                .to_string(),
        ),
        (
            "pkg/Eta.as",
            "package pkg { public interface Eta { function act():void; } \
             public class EtaImpl implements Eta { public function act():void {} } }"
                .to_string(),
        ),
        (
            "pkg/Theta.as",
            "package pkg { public final class Theta extends Beta {} }".to_string(),
        ),
        (
            "other/Delta.as",
            "package other { import pkg.Beta; public class Delta extends Beta { \
             public static function create():Delta { var d:Delta = new Delta(); d.x = 42; return d; } } }"
                .to_string(),
        ),
        (
            "Zeta.as",
            "package { public class Zeta { public var z:String; } }".to_string(),
        ),
    ]
}

#[test]
fn jobs_one_equals_jobs_four_compiled_output() {
    let specs = multi_unit_specs();
    for conservative in [false, true] {
        let serial = compile_jobs(1, conservative, &specs);
        assert_eq!(
            serial.result,
            "Ok",
            "conservative={conservative} jobs=1 fixture must compile: {}",
            serial.errors.join("; ")
        );
        assert!(
            serial.units.iter().all(|(_, sha)| sha.is_some()),
            "conservative={conservative} every unit must generate ABC: {:?}",
            serial.units
        );
        let parallel = compile_jobs(4, conservative, &specs);
        assert_eq!(
            parallel.result, serial.result,
            "conservative={conservative} result jobs=1 vs jobs=4"
        );
        assert_eq!(
            parallel.errors, serial.errors,
            "conservative={conservative} diagnostics jobs=1 vs jobs=4"
        );
        assert_eq!(
            parallel.units, serial.units,
            "conservative={conservative} normalized ABC jobs=1 vs jobs=4"
        );
        assert_eq!(
            parallel.raw_units, serial.raw_units,
            "conservative={conservative} raw unit bytes jobs=1 vs jobs=4"
        );
    }
}
