//! Slice-2 parallel AS3 parse (FLEX-1): batch1 `Parse1` under
//! `jobs=1` vs `jobs=4` must be identical — per-unit definitions,
//! dependencies (order included), censuses, diagnostics, resolve
//! histories, ABC bytes, symbol table, benchmark marks and error
//! surfaces. Also: concurrent `AbcCache` queries (the slice-2
//! `Sync` conversion) must agree with the serial answers.
//! Timings are printed, never asserted.

use std::collections::HashMap;
use std::time::Instant;

use asc_frontend::typed::ClassCatalog as _;
use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    RecordingBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn real_compilers() -> (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) {
    (
        // Non-strict: parse1 equivalence is the subject; strict
        // inherited-member checks against sibling units are a
        // separate (already-covered) behavior.
        AscAdapter::new().with_strict(false),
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
    (
        format!(
            "src={} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} diags={:?} ctx={:?} hist={:?} amb={:?} gen_text={:?}",
            unit.source_name,
            unit.definitions,
            unit.dependencies,
            unit.dependency_kinds,
            unit.defined_classes,
            referenced,
            unit.implements_interfaces,
            unit.diagnostics,
            attrs,
            unit.resolve_state.inheritance_history,
            unit.resolve_state.ambiguous,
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

fn compile_batch1(jobs: usize, specs: &[(&str, String)]) -> Outcome {
    let (asc, mxml, css, swc) = real_compilers();
    let config = CompileConfig {
        conservative: true,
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
        (
            "pkg/Alpha.as",
            "package pkg { public class Alpha { public var x:int; \
             public function run():int { return 1; } } }"
                .to_string(),
        ),
        (
            "pkg/Beta.as",
            "package pkg { public class Beta extends Alpha { \
             public var other:Alpha; public function go():Alpha { return other; } } }"
                .to_string(),
        ),
        (
            "pkg/Gamma.as",
            "package pkg { [Event(name=\"go\", type=\"pkg.Alpha\")] \
             public class Gamma { public var a:Alpha; } }"
                .to_string(),
        ),
        (
            "pkg/Delta.as",
            "package pkg { import flash.display.Sprite; \
             public class Delta extends Sprite { public var v:Vector.<int>; } }"
                .to_string(),
        ),
        (
            "pkg/Epsilon.as",
            "package pkg { public function helper():void { trace(\"x\"); } \
             public class Epsilon { public function m():void { helper(); } } }"
                .to_string(),
        ),
        (
            "Zeta.as",
            "package { public class Zeta { public var z:String; } }".to_string(),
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
    ]
}

#[test]
fn batch1_parse1_jobs1_vs_jobs4_identical() {
    let specs = multi_unit_specs();
    let serial = compile_batch1(1, &specs);
    assert_eq!(
        serial.result,
        "Ok",
        "serial compile: {}",
        serial.errors.join("; ")
    );
    assert_eq!(serial.units.len(), 8);
    let parallel = compile_batch1(4, &specs);
    assert_same_outcome(&serial, &parallel);
}

#[test]
fn batch1_parse1_error_first_in_source_order() {
    let specs: Vec<(&str, String)> = vec![
        (
            "pkg/Good1.as",
            "package pkg { public class Good1 {} }".to_string(),
        ),
        (
            "pkg/Bad.as",
            "package pkg { public class Bad { public function broken( { } }".to_string(),
        ),
        (
            "pkg/Good2.as",
            "package pkg { public class Good2 {} }".to_string(),
        ),
    ];
    let serial = compile_batch1(1, &specs);
    assert!(serial.result.starts_with("Err("), "{}", serial.result);
    let parallel = compile_batch1(4, &specs);
    assert_same_outcome(&serial, &parallel);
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
fn batch1_parse1_large_units_timing_and_identity() {
    let owned: Vec<(String, String)> = (0..12)
        .map(|i| {
            (
                format!("big/Big{i}.as"),
                big_source(&format!("Big{i}"), 250),
            )
        })
        .collect();
    let specs: Vec<(&str, String)> = owned.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    let t0 = Instant::now();
    let serial = compile_batch1(1, &specs);
    let serial_elapsed = t0.elapsed();
    let t0 = Instant::now();
    let parallel = compile_batch1(4, &specs);
    let parallel_elapsed = t0.elapsed();
    eprintln!(
        "batch1 parse timing: 12 units x 250 methods jobs=1 {serial_elapsed:?} jobs=4 {parallel_elapsed:?}"
    );
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert_same_outcome(&serial, &parallel);
}

/// Stage-isolated: trait `parse1` serial loop vs `parse1_batch`
/// over the same large units. Identity asserted; timing printed.
#[test]
fn parse1_batch_stage_timing_and_identity() {
    let owned: Vec<(String, String)> = (0..16)
        .map(|i| {
            (
                format!("big/Big{i}.as"),
                big_source(&format!("Big{i}"), 250),
            )
        })
        .collect();
    let sources: Vec<Source> = owned
        .iter()
        .map(|(name, text)| Source::inline(name.clone(), mime::AS, text.clone()))
        .collect();
    let asc = AscAdapter::new().with_strict(false);
    let symbols = SymbolTable::default();

    let mut serial_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let t0 = Instant::now();
    {
        let mut symbols_mut = SymbolTable::default();
        for (source, unit) in sources.iter().zip(serial_units.iter_mut()) {
            asc.parse1(source, unit, &mut symbols_mut)
                .expect("serial parse1");
        }
    }
    let serial_elapsed = t0.elapsed();

    let mut batch_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(batch_units.iter_mut()).collect();
    let t0 = Instant::now();
    let results = asc
        .parse1_batch(&mut items, &symbols, 4)
        .expect("batch supported");
    let batch_elapsed = t0.elapsed();
    eprintln!(
        "parse1 stage timing: 16 units x 250 methods serial {serial_elapsed:?} batch jobs=4 {batch_elapsed:?}"
    );
    for result in &results {
        result.as_ref().expect("batch parse1");
    }
    drop(items);
    let serial_proj: Vec<String> = serial_units.iter().map(|u| unit_projection(u).0).collect();
    let batch_proj: Vec<String> = batch_units.iter().map(|u| unit_projection(u).0).collect();
    assert_eq!(serial_proj, batch_proj);
}

fn view_projection(
    symbols: &SymbolTable,
    cache: &flex_compiler_core::AbcCache,
    qname: &str,
) -> String {
    match flex_compiler_core::AbcMemberTables::new(symbols, cache).class_view(qname) {
        Some(view) => class_projection(&view),
        None => String::new(),
    }
}

fn class_projection(view: &asc_frontend::typed::ClassView) -> String {
    let mut members = view.members.clone();
    members.sort();
    let mut interfaces = view.interfaces.clone();
    interfaces.sort();
    format!(
        "{} base={:?} ifaces={:?} members={:?} details={} iface={} final={}",
        view.qname,
        view.base,
        interfaces,
        members,
        view.member_details.len(),
        view.is_interface,
        view.is_final
    )
}

#[test]
fn abc_cache_concurrent_queries_agree_with_serial() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<flex_compiler_core::AbcCache>();

    let dir = std::env::temp_dir().join(format!(
        "flex_core_abc_cache_concurrent_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let sib = dir.join("Sib.as");
    let sib2 = dir.join("Sib2.as");
    std::fs::write(
        &sib,
        "package pkg { public class Sib { public var v:int; \
         public function m():void {} } }",
    )
    .expect("write Sib.as");
    std::fs::write(
        &sib2,
        "package pkg { public class Sib2 extends Sib { \
         public function n():void {} } }",
    )
    .expect("write Sib2.as");

    let mut symbols = SymbolTable::default();
    symbols.define("pkg.Sib", &sib.to_string_lossy());
    symbols.define("pkg.Sib2", &sib2.to_string_lossy());

    let cache = flex_compiler_core::AbcCache::new();
    let baseline: Vec<String> = ["pkg.Sib", "pkg.Sib2"]
        .iter()
        .map(|q| view_projection(&symbols, &cache, q))
        .collect();
    assert!(baseline.iter().all(|s| !s.is_empty()), "{baseline:?}");

    // Shared-cache concurrency: duplicate parses (if any) are
    // discarded first-insert-wins; every answer equals serial.
    let run_queries = |symbols: &SymbolTable, cache: &flex_compiler_core::AbcCache| {
        ["pkg.Sib", "pkg.Sib2", "pkg.Sib"]
            .iter()
            .map(|q| view_projection(symbols, cache, q))
            .collect::<Vec<String>>()
    };
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..8 {
            let symbols_ref = &symbols;
            let cache_ref = &cache;
            handles.push(scope.spawn(move || run_queries(symbols_ref, cache_ref)));
        }
        for handle in handles {
            let got = handle.join().expect("query thread panicked");
            assert_eq!(got[0], baseline[0]);
            assert_eq!(got[1], baseline[1]);
            assert_eq!(got[2], baseline[0]);
        }
    });

    // Fresh cache per thread: independent duplicate parses agree.
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..4 {
            let symbols_ref = &symbols;
            handles.push(scope.spawn(move || {
                let fresh = flex_compiler_core::AbcCache::new();
                run_queries(symbols_ref, &fresh)
            }));
        }
        for handle in handles {
            let got = handle.join().expect("fresh-cache thread panicked");
            assert_eq!(got[0], baseline[0]);
            assert_eq!(got[1], baseline[1]);
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
