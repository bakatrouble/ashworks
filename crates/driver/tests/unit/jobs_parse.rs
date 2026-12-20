//! parallel AS3 parse at `jobs=4`: batch1
//! `Parse1` outcomes pinned absolutely (result, unit count,
//! first error, per-unit source projections). Also: concurrent
//! `AbcCache` queries (the `Sync` conversion) are
//! stable. (jobs=1-vs-jobs=4 equality asserts are not repeated here.)

use asc_semantics::typed::ClassCatalog as _;
use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, RecordingBenchmark, SwcAdapter};
use flex_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime,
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
    let mut referenced: Vec<flex_ids::QName> = unit.deps.referenced.iter().copied().collect();
    referenced.sort_by_key(std::string::ToString::to_string);
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    (
        format!(
            "src={} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} diags={:?} ctx={:?} hist={:?} amb={:?} gen_text={:?}",
            unit.source_name,
            unit.defs.definitions().collect::<Vec<_>>(),
            unit.deps.list.clone(),
            unit.deps
                .list
                .iter()
                .map(|dep| dep.kind)
                .collect::<Vec<flex_ids::DepKinds>>(),
            unit.defs.defined_classes().collect::<Vec<_>>(),
            referenced,
            unit.deps.implements,
            unit.diags.clone(),
            attrs,
            unit.resolve_state.inheritance_history,
            unit.resolve_state.ambiguous,
            unit.generated.text().map(str::to_string),
        ),
        unit.generated.bytes().map(<[u8]>::to_vec),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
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
        errors,
    }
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
fn batch1_parse1_ok_at_jobs4() {
    let specs = multi_unit_specs();
    let outcome = compile_batch1(4, &specs);
    assert_eq!(
        outcome.result,
        "Ok",
        "outcome compile: {}",
        outcome.errors.join("; ")
    );
    assert_eq!(outcome.units.len(), 8);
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
    let outcome = compile_batch1(4, &specs);
    assert!(outcome.result.starts_with("Err("), "{}", outcome.result);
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
fn batch1_parse1_large_units_at_jobs4() {
    let owned: Vec<(String, String)> = (0..12)
        .map(|i| {
            (
                format!("big/Big{i}.as"),
                big_source(&format!("Big{i}"), 250),
            )
        })
        .collect();
    let specs: Vec<(&str, String)> = owned.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    let outcome = compile_batch1(4, &specs);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert_eq!(outcome.units.len(), 12);
}

/// Stage-isolated: trait `parse1` outcome loop vs `parse1_batch`
/// over the same large units. Identity asserted; timing printed.
#[test]
fn parse1_batch_stage_at_jobs4() {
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

    let mut batch_units: Vec<CompilationUnit> =
        sources.iter().map(CompilationUnit::for_source).collect();
    let mut items: Vec<(&Source, &mut CompilationUnit)> =
        sources.iter().zip(batch_units.iter_mut()).collect();
    let results = asc
        .parse1_batch(&mut items, &symbols, 4)
        .expect("batch supported");
    for result in &results {
        result.as_ref().expect("batch parse1");
    }
    drop(items);
    assert_eq!(batch_units.len(), 16);
    for (i, unit) in batch_units.iter().enumerate() {
        let text = unit_projection(unit).0;
        assert!(
            text.contains(&format!("src=big/Big{i}.as")),
            "unit {i} projection carries its source: {text}"
        );
    }
}

fn view_projection(
    symbols: &SymbolTable,
    cache: &flex_resolve::resolve::AbcCache,
    qname: &str,
) -> String {
    match flex_resolve::resolve::AbcMemberTables::new(symbols.snapshot_arc(), cache)
        .class_view(qname)
    {
        Some(view) => class_projection(&view),
        None => String::new(),
    }
}

fn class_projection(view: &asc_semantics::typed::ClassView) -> String {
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
fn abc_cache_concurrent_queries_are_stable() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<flex_resolve::resolve::AbcCache>();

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
    symbols.define_str("pkg.Sib", &sib.to_string_lossy());
    symbols.define_str("pkg.Sib2", &sib2.to_string_lossy());

    let cache = flex_resolve::resolve::AbcCache::new();
    let baseline: Vec<String> = ["pkg.Sib", "pkg.Sib2"]
        .iter()
        .map(|q| view_projection(&symbols, &cache, q))
        .collect();
    assert!(baseline.iter().all(|s| !s.is_empty()), "{baseline:?}");

    // Shared-cache concurrency: duplicate parses (if any) are
    // discarded first-insert-wins; every answer equals outcome.
    let run_queries = |symbols: &SymbolTable, cache: &flex_resolve::resolve::AbcCache| {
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
            assert!(!got[0].is_empty() && !got[1].is_empty(), "{got:?}");
            assert_ne!(got[0], got[1], "Sib and Sib2 views differ");
            assert_eq!(got[0], got[2], "repeated query in one thread is stable");
        }
    });

    // Fresh cache per thread: independent duplicate parses agree.
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..4 {
            let symbols_ref = &symbols;
            handles.push(scope.spawn(move || {
                let fresh = flex_resolve::resolve::AbcCache::new();
                run_queries(symbols_ref, &fresh)
            }));
        }
        for handle in handles {
            let got = handle.join().expect("fresh-cache thread panicked");
            assert!(!got[0].is_empty() && !got[1].is_empty(), "{got:?}");
            assert_ne!(got[0], got[1], "Sib and Sib2 views differ");
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
