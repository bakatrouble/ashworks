//! Slice-7 batch2 runs (FLEX-1): contiguous same-stage runs in
//! `batch2` (`conservative=false`, the compc shape) reuse the
//! batch1 hooks identically jobs=1 vs jobs=4; `Parse1` stays
//! serial — proven by schedule tests in
//! `jobs_batch2_parse1.rs` showing grouped parse1 changes
//! MultiName promotion outcomes.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

use super::jobs_counting::{Counters, Counting};

fn unit_projection(unit: &CompilationUnit) -> (String, Option<Vec<u8>>) {
    let mut referenced: Vec<&String> = unit.referenced_names.iter().collect();
    referenced.sort();
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    let rs = &unit.resolve_state;
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} ticket={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?}",
            unit.source_name,
            unit.workflow,
            unit.definitions,
            unit.dependencies,
            unit.dependency_kinds,
            unit.defined_classes,
            referenced,
            unit.implements_interfaces,
            unit.implements_entry_ordinal,
            unit.interface_first_dep,
            unit.file_private_ticket,
            unit.placeholders,
            unit.diagnostics,
            attrs,
            rs.inheritance_history,
            rs.namespace_history,
            rs.type_history,
            rs.expression_history,
            rs.ambiguous,
            rs.import_packages,
            rs.import_definitions,
            unit.generated_text,
            unit.embeds,
            unit.embed_classes,
        ),
        unit.bytes.clone(),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    symbols: HashMap<String, String>,
    marks: Vec<String>,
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
    let (result, units, errors) = {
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
            Ok(link) => (
                "Ok".to_string(),
                link.units.iter().map(unit_projection).collect(),
                errors,
            ),
            Err(e) => (format!("Err({e})"), Vec::new(), errors),
        }
    };
    Outcome {
        result,
        units,
        symbols: symbols.definitions.clone(),
        marks: bench.marks.clone(),
        errors,
    }
}

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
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
fn batch2_runs_jobs1_vs_jobs4_identical_and_fire() {
    let specs = multi_specs();
    let counts = Arc::new(Counters::default());
    let serial = compile_b2(1, false, &specs, &counts);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    for (label, c) in [
        ("preprocess", &counts.pre),
        ("parse2", &counts.parse2),
        ("analyze", &counts.analyze),
        ("postprocess", &counts.post),
        ("generate", &counts.prepare),
    ] {
        assert!(
            c.load(Ordering::SeqCst) >= 1,
            "{label} batch must fire at jobs=1 too (pool of one, FLEX-253)"
        );
    }
    let parallel = compile_b2(4, false, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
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
fn batch2_syntax_error_determinism() {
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
    let serial = compile_b2(1, false, &specs, &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = compile_b2(4, false, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn batch2_analyze_error_determinism() {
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
    let serial = compile_b2(1, true, &specs, &counts);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = compile_b2(4, true, &specs, &counts);
    assert_same_outcome(&serial, &parallel);
}
