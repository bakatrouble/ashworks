//! Slice-4 parallel semantics (FLEX-1): batch1 `Parse2` /
//! `Analyze1..4` / `Postprocess` under `jobs=1` vs `jobs=4` must
//! be identical — full unit projections (definitions, ordered
//! dependencies + kind codes, resolve histories, diagnostics,
//! generated text, ABC bytes, context), symbol table, benchmark
//! marks and error surfaces. Also: stage-isolated
//! `analyze_batch` vs the serial analyze loop per pass,
//! analyze-error first-in-source-order, `batch2` untouched
//! (serial at any jobs), and `jobs=0` serial fallback. Timings
//! are printed, never asserted.

use std::collections::HashMap;
use std::time::Instant;

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn real_compilers(strict: bool) -> (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) {
    (
        AscAdapter::new().with_strict(strict),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )
}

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
             ipkg={:?} idef={:?} gen_text={:?}",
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

fn compile(jobs: usize, conservative: bool, strict: bool, specs: &[(&str, String)]) -> Outcome {
    let (asc, mxml, css, swc) = real_compilers(strict);
    let config = CompileConfig {
        conservative,
        benchmark_details: 5,
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let (result, units, errors) = {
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

fn multi_unit_specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Gamma.as", "package pkg { import pkg.Alpha; public class Gamma { public var a:Alpha; } }".to_string()),
        ("pkg/Delta.as", "package pkg { public class Delta { public var v:Vector.<int>; } }".to_string()),
        ("pkg/Epsilon.as", "package pkg { public function helper():void { trace(\"x\"); } public class Epsilon { public function m():void { helper(); } } }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
        ("pkg/Eta.as", "package pkg { public interface Eta { function act():void; } public class EtaImpl implements Eta { public function act():void {} } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
    ]
}

/// Sibling-only specs (no external types): clean under strict,
/// exercising the strict import harvest + `resolveType` prune.
fn strict_specs() -> Vec<(&'static str, String)> {
    multi_unit_specs()
        .into_iter()
        .filter(|(name, _)| !name.contains("Delta"))
        .collect()
}

#[test]
fn batch1_analyze_jobs1_vs_jobs4_identical() {
    let specs = multi_unit_specs();
    let serial = compile(1, true, false, &specs);
    assert_eq!(
        serial.result,
        "Ok",
        "serial compile: {}",
        serial.errors.join("; ")
    );
    assert_eq!(serial.units.len(), 8);
    let parallel = compile(4, true, false, &specs);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn batch1_analyze_strict_siblings_jobs1_vs_jobs4_identical() {
    let specs = strict_specs();
    let serial = compile(1, true, true, &specs);
    assert_eq!(
        serial.result,
        "Ok",
        "serial strict compile: {}",
        serial.errors.join("; ")
    );
    let parallel = compile(4, true, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// Two strict-analyze-broken units: the first error in source
/// order (analyze stage) must surface identically at jobs=4.
#[test]
fn batch1_analyze_error_first_in_source_order() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 { public var v:int; } }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { public class Bad { public function m():void { \
             nosuchMethodXYZ(); } } }"
                .to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 { public var w:String; } }".to_string(),
        ),
        (
            "pkg/Bad2.as",
            "package pkg { public class Bad2 { public function m():void { \
             alsoMissingQQQ(); } } }"
                .to_string(),
        ),
    ];
    let serial = compile(1, true, true, &specs);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    assert!(
        serial.result.contains("Analyze1") && serial.result.contains("Bad.as"),
        "first analyze error must surface: {}",
        serial.result
    );
    assert!(
        !serial.result.contains("Bad2.as"),
        "later broken unit must not surface: {}",
        serial.result
    );
    let parallel = compile(4, true, true, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// `batch2` stays serial by design: jobs must not change its
/// outcome (the hooks are batch1-barrier only).
#[test]
fn batch2_jobs4_matches_jobs1_serial() {
    let specs = multi_unit_specs();
    let serial = compile(1, false, false, &specs);
    assert_eq!(
        serial.result,
        "Ok",
        "serial batch2 compile: {}",
        serial.errors.join("; ")
    );
    let parallel = compile(4, false, false, &specs);
    assert_same_outcome(&serial, &parallel);
}

/// `jobs=0` (and any `jobs<=1`) never takes a batch path.
#[test]
fn jobs_zero_falls_back_to_serial() {
    let specs = multi_unit_specs();
    let serial = compile(1, true, false, &specs);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    let zero = compile(0, true, false, &specs);
    assert_same_outcome(&serial, &zero);
}

fn prepared_world(
    strict: bool,
    specs: &[(&str, String)],
) -> (AscAdapter, Vec<Source>, Vec<CompilationUnit>, SymbolTable) {
    let asc = AscAdapter::new().with_strict(strict);
    let sources: Vec<Source> = specs
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
        .collect();
    let mut symbols = SymbolTable::default();
    let mut units: Vec<CompilationUnit> = sources.iter().map(CompilationUnit::for_source).collect();
    for (source, unit) in sources.iter().zip(units.iter_mut()) {
        asc.parse1(source, unit, &mut symbols).expect("parse1");
    }
    // Mirror `resolveInheritance`'s registration (minus factory
    // stubs, which `analyze_with` seeds into its own clone).
    for unit in &units {
        for definition in &unit.definitions {
            symbols.define(definition, &unit.source_name);
        }
    }
    (asc, sources, units, symbols)
}

fn batch_strings(
    asc: &AscAdapter,
    sources: &[Source],
    units: &mut [CompilationUnit],
    symbols: &SymbolTable,
    pass: u8,
    jobs: usize,
) -> Vec<String> {
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(units.iter_mut()).collect();
    asc.analyze_batch(&mut items, pass, symbols, jobs)
        .expect("batch supported")
        .iter()
        .map(|r| match r {
            Ok(()) => "Ok".to_string(),
            Err(e) => format!("Err({e})"),
        })
        .collect()
}

/// Stage-isolated: serial `analyze` loop vs `analyze_batch` per
/// pass 1..=4 over the same worlds — results/projections identical.
#[test]
fn analyze_batch_stage_matches_serial_loop() {
    let mut specs = strict_specs();
    specs.push((
        "pkg/Bad.as",
        "package pkg { public class Bad { public function m():void { \
         nosuchMethodXYZ(); } } }"
            .to_string(),
    ));
    let (asc_s, sources_s, mut units_s, mut symbols_s) = prepared_world(true, &specs);
    let (asc_b, sources_b, mut units_b, symbols_b) = prepared_world(true, &specs);
    let (asc_1, sources_1, mut units_1, symbols_1) = prepared_world(true, &specs);

    for pass in 1..=4_u8 {
        let serial: Vec<String> = sources_s
            .iter()
            .zip(units_s.iter_mut())
            .map(|(s, u)| match asc_s.analyze(s, pass, u, &mut symbols_s) {
                Ok(()) => "Ok".to_string(),
                Err(e) => format!("Err({e})"),
            })
            .collect();
        // FLEX-253: jobs=1 = pool of one worker, identical results.
        let batch1 = batch_strings(&asc_1, &sources_1, &mut units_1, &symbols_1, pass, 1);
        assert_eq!(serial, batch1, "analyze pass {pass} jobs=1 batch differs");
        let t0 = Instant::now();
        let batch = batch_strings(&asc_b, &sources_b, &mut units_b, &symbols_b, pass, 4);
        let _ = t0.elapsed();
        assert_eq!(serial, batch, "analyze pass {pass} results differ");
        let serial_proj: Vec<_> = units_s.iter().map(unit_projection).collect();
        let batch_proj: Vec<_> = units_b.iter().map(unit_projection).collect();
        assert_eq!(serial_proj, batch_proj, "analyze pass {pass} units differ");
    }
    // Parse2/Postprocess batch contract: always pool-backed
    // (jobs=1 = pool of one worker; singletons included).
    let mut one: Vec<(&Source, &mut CompilationUnit)> =
        sources_b.iter().zip(units_b.iter_mut()).collect();
    let lens: Vec<usize> = vec![
        asc_b.parse2_batch(&mut one, 1).expect("jobs=1 batch").len(),
        asc_b
            .postprocess_batch(&mut one, 1)
            .expect("jobs=1 batch")
            .len(),
        asc_b
            .parse2_batch(&mut one[..1], 4)
            .expect("singleton batch")
            .len(),
        asc_b
            .postprocess_batch(&mut one[..1], 4)
            .expect("singleton batch")
            .len(),
    ];
    assert_eq!(lens, [one.len(), one.len(), 1, 1]);
}

fn big_source(class: &str, methods: usize) -> String {
    let mut text = format!("package big {{ public class {class} {{");
    {
        use std::fmt::Write as _;
        for i in 0..methods {
            let _ = write!(
                text,
                " public function m{i}(a{i}:int, b{i}:String):int {{ \
                 var local{i}:int = a{i} + {i}; return local{i}; }}"
            );
        }
    }
    text.push_str(" } }");
    text
}

#[test]
fn analyze_batch_large_units_timing_and_identity() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AscAdapter>();
    let owned: Vec<(String, String)> = (0..8)
        .map(|i| {
            (
                format!("big/Big{i}.as"),
                big_source(&format!("Big{i}"), 250),
            )
        })
        .collect();
    let specs: Vec<(&str, String)> = owned.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    let (asc_s, sources_s, mut units_s, mut symbols_s) = prepared_world(false, &specs);
    let (asc_b, sources_b, mut units_b, symbols_b) = prepared_world(false, &specs);

    let t0 = Instant::now();
    for (s, u) in sources_s.iter().zip(units_s.iter_mut()) {
        asc_s
            .analyze(s, 2, u, &mut symbols_s)
            .expect("serial analyze");
    }
    let serial_elapsed = t0.elapsed();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources_b.iter().zip(units_b.iter_mut()).collect();
    let t0 = Instant::now();
    for result in asc_b
        .analyze_batch(&mut items, 2, &symbols_b, 4)
        .expect("batch supported")
    {
        result.expect("batch analyze");
    }
    let batch_elapsed = t0.elapsed();
    eprintln!(
        "analyze2 stage timing: 8 units x 250 methods serial {serial_elapsed:?} batch jobs=4 {batch_elapsed:?}"
    );
    let serial_proj: Vec<_> = units_s.iter().map(unit_projection).collect();
    let batch_proj: Vec<_> = units_b.iter().map(unit_projection).collect();
    assert_eq!(serial_proj, batch_proj);
}
