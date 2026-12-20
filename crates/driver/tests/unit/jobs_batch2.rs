//! batch2 runs at `jobs=4`: contiguous
//! same-stage runs in `batch2` (`conservative=false`, the compc
//! shape) fire the batch1 hooks; `Parse1` stays serial —
//! proven by schedule tests in `jobs_batch2_parse1.rs` showing
//! grouped parse1 changes MultiName promotion outcomes.
//! (jobs=1-vs-jobs=4 equality asserts are not repeated here.)

use std::sync::Arc;
use std::sync::atomic::Ordering;

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, RecordingBenchmark, SwcAdapter};
use ash_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

use super::jobs_counting::{Counters, Counting};

struct Outcome {
    result: String,
    errors: Vec<String>,
}

fn compile_b2(
    jobs: usize,
    strict: bool,
    specs: &[(&str, String)],
    counts: &Arc<Counters>,
) -> Outcome {
    let counting = Counting {
        inner: Box::new(AscAdapter::new().with_strict(strict)),
        counts: Arc::clone(counts),
    };
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative: false,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, errors) = {
        let mut driver = Driver::new(
            config,
            vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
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
            Ok(_link) => ("Ok".to_string(), errors),
            Err(e) => (format!("Err({e})"), errors),
        }
    };
    Outcome { result, errors }
}

fn multi_specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Gamma.as", "package pkg { import pkg.Alpha; public class Gamma { public var a:Alpha; } }".to_string()),
        ("pkg/Eta.as", "package pkg { public interface Eta { function act():void; } public class EtaImpl implements Eta { public function act():void {} } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
    ]
}

#[test]
fn batch2_runs_at_jobs4_and_fire() {
    let specs = multi_specs();
    let counts = Arc::new(Counters::default());
    let outcome = compile_b2(4, false, &specs, &counts);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    for (label, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(
            c.load(Ordering::SeqCst) >= 1,
            "{label} batch must fire at jobs=1 too (pool of one, )"
        );
    }
    for (label, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(c.load(Ordering::SeqCst) >= 1, "{label} run must fire");
    }
}

#[test]
fn batch2_syntax_error_first_is_bad1() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad1.as",
            "package pkg { public class Bad1 { public function broken( { } }".to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function alsoBroken( { } }".to_string(),
        ),
    ];
    let counts = Arc::new(Counters::default());
    let outcome = compile_b2(4, false, &specs, &counts);
    assert!(outcome.result.starts_with("Err("), "{}", outcome.result);
    // Every recorded failure surfaces, first in source order.
    let bad1 = outcome.result.find("Bad1.as").expect("Bad1.as in outcome");
    let bad2 = outcome.result.find("Bad2.as").expect("Bad2.as in outcome");
    assert!(bad1 < bad2, "failures in source order: {}", outcome.result);
}

#[test]
fn batch2_analyze_error_first_is_bad() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { public class Bad { public function m():void { nosuchMethodXYZ(); } } }"
                .to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function m():void { alsoMissingQQQ(); } } }"
                .to_string(),
        ),
    ];
    let counts = Arc::new(Counters::default());
    let outcome = compile_b2(4, true, &specs, &counts);
    assert!(outcome.result.starts_with("Err("), "{}", outcome.result);
    // Every recorded failure surfaces, first in source order.
    let bad = outcome.result.find("Bad.as").expect("Bad.as in outcome");
    let bad2 = outcome.result.find("Bad2.as").expect("Bad2.as in outcome");
    assert!(bad < bad2, "failures in source order: {}", outcome.result);
}
