//! Slice-6 split-generate proofs (FLEX-1): ticket-assigning SWC
//! pre-link shape, cached compiles (miss + hit), include-bearing
//! units, and mixed-compiler sweeps falling back serial. Full
//! projections identical jobs=1 vs jobs=4 throughout.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use flex_compiler_core::{
    AscAdapter, CacheStats, CompilationUnit, CompileConfig, CssAdapter, DependencyPreLink, Driver,
    MxmlAdapter, NoPreLink, RecordingBenchmark, Source, SourcePath, SubCompiler, SwcAdapter,
    SwcLibpath, SymbolTable, mime,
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
    stats: Option<CacheStats>,
}

fn finish(
    compiled: Result<flex_compiler_core::LinkInput, flex_compiler_core::CompileError>,
    errors: Vec<String>,
    stats: Option<CacheStats>,
    symbols: &SymbolTable,
    marks: Vec<String>,
) -> Outcome {
    let (result, units) = match compiled {
        Ok(link) => (
            "Ok".to_string(),
            link.units.iter().map(unit_projection).collect(),
        ),
        Err(e) => (format!("Err({e})"), Vec::new()),
    };
    Outcome {
        result,
        units,
        symbols: symbols.definitions.clone(),
        marks,
        errors,
        stats,
    }
}

fn assert_same_outcome(a: &Outcome, b: &Outcome) {
    assert_eq!(a.result, b.result, "result differs");
    assert_eq!(a.units, b.units, "unit projections differ");
    assert_eq!(a.symbols, b.symbols, "symbol tables differ");
    assert_eq!(a.marks, b.marks, "benchmark marks differ");
    assert_eq!(a.errors, b.errors, "driver errors differ");
}

fn specs() -> Vec<(&'static str, String)> {
    vec![
        ("pkg/Alpha.as", "package pkg { public class Alpha { public var x:int; public function run():int { return 1; } } }".to_string()),
        ("pkg/Beta.as", "package pkg { public class Beta extends Alpha { public var other:Alpha; public function go():Alpha { return other; } } }".to_string()),
        ("pkg/Theta.as", "package pkg { public final class Theta extends Beta {} }".to_string()),
        ("Zeta.as", "package { public class Zeta { public var z:String; } }".to_string()),
    ]
}

fn inline_roots(specs: &[(&str, String)]) -> Vec<Source> {
    specs
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
        .collect()
}

/// Ticket-assigning shape: a real `DependencyPreLink` with an
/// (empty) SWC libpath — `assigns_file_private_tickets()` is
/// true, so slice 5 stayed serial; slice 6 replays assignment.
#[test]
fn real_swc_ticket_prelink_identical() {
    let run = |jobs: usize| -> Outcome {
        let asc = AscAdapter::new().with_strict(false);
        let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
        let config = CompileConfig {
            conservative: true,
            benchmark_details: 5,
            jobs,
            ..CompileConfig::default()
        };
        let mut bench = RecordingBenchmark::default();
        let mut symbols = SymbolTable::default();
        let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
        let (compiled, errors, stats) = {
            let mut driver = Driver::new(
                config,
                vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
                &mut bench,
            );
            let compiled = driver.compile(inline_roots(&specs()), &mut symbols, &mut pre);
            let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
            let stats = driver.cache_stats();
            (compiled, errors, stats)
        };
        finish(compiled, errors, stats, &symbols, bench.marks.clone())
    };
    let serial = run(1);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("ticket=Some(")),
        "ticket fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    assert_same_outcome(&serial, &run(4));
}

static CACHE_SEQ: AtomicU64 = AtomicU64::new(0);

fn cache_dir(tag: &str) -> PathBuf {
    let seq = CACHE_SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-jobs-gen-cache-{tag}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn compile_cache(jobs: usize, dir: &Path, specs: &[(&str, String)]) -> Outcome {
    let asc = AscAdapter::new().with_strict(false);
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        conservative: true,
        benchmark_details: 5,
        jobs,
        incremental_cache_dir: Some(dir.to_path_buf()),
        ..CompileConfig::default()
    };
    let mut bench = RecordingBenchmark::default();
    let mut symbols = SymbolTable::default();
    let roots = inline_roots(specs);
    let (compiled, errors, stats) = {
        let mut driver = Driver::new(
            config,
            vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
            &mut bench,
        );
        let mut pre = NoPreLink;
        let compiled = driver.compile(roots, &mut symbols, &mut pre);
        let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
        let stats = driver.cache_stats();
        (compiled, errors, stats)
    };
    finish(compiled, errors, stats, &symbols, bench.marks.clone())
}

/// Cached compiles (slice 6: gate inside the replay): miss runs
/// store identically at jobs=1/4; warm reruns hit identically.
#[test]
fn cached_compile_miss_and_hit_identical() {
    let specs = specs();
    let dir1 = cache_dir("serial");
    let dir4 = cache_dir("parallel");
    let s1 = compile_cache(1, &dir1, &specs);
    assert_eq!(s1.result, "Ok", "{}", s1.errors.join("; "));
    let s4 = compile_cache(4, &dir4, &specs);
    assert_same_outcome(&s1, &s4);
    let (st1, st4) = (s1.stats.expect("stats"), s4.stats.expect("stats"));
    assert_eq!(st1.hits, 0);
    assert_eq!(st4.hits, 0, "cold parallel run must miss");
    assert!(st4.stores > 0, "cold parallel run must store: {st4:?}");
    assert_eq!(st1.stores, st4.stores);

    let h1 = compile_cache(1, &dir1, &specs);
    let h4 = compile_cache(4, &dir4, &specs);
    assert_same_outcome(&h1, &h4);
    assert_same_outcome(&s1, &h4);
    let (ht1, ht4) = (h1.stats.expect("stats"), h4.stats.expect("stats"));
    assert!(ht1.hits > 0, "warm serial run must hit: {ht1:?}");
    assert_eq!(ht1.hits, ht4.hits, "warm parallel hits must match");
    let _ = std::fs::remove_dir_all(&dir1);
    let _ = std::fs::remove_dir_all(&dir4);
}

/// `include`-bearing unit: the included declarations merge into
/// the host program at every stage (slice 6 admits them).
#[test]
fn include_bearing_units_identical() {
    let dir = std::env::temp_dir().join(format!("flex-jobs-gen-inc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    std::fs::write(dir.join("part.as"), "public var p:Part;").expect("write part");
    std::fs::write(
        dir.join("Part.as"),
        "package pkg { public class Part { public var v:int; } }",
    )
    .expect("write Part");
    std::fs::write(
        dir.join("Main.as"),
        "package pkg { public class Main { include \"part.as\"; } }",
    )
    .expect("write main");
    std::fs::write(
        dir.join("Sibling.as"),
        "package pkg { public class Sibling { public var m:Main; } }",
    )
    .expect("write sibling");

    let run = |jobs: usize| -> Outcome {
        let asc = AscAdapter::new().with_strict(false);
        let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
        let config = CompileConfig {
            conservative: true,
            benchmark_details: 5,
            jobs,
            ..CompileConfig::default()
        };
        let mut bench = RecordingBenchmark::default();
        let mut symbols = SymbolTable::default();
        let roots = vec![
            Source::file(dir.join("Part.as"), mime::AS),
            Source::file(dir.join("Main.as"), mime::AS),
            Source::file(dir.join("Sibling.as"), mime::AS),
        ];
        let (compiled, errors, stats) = {
            let mut driver = Driver::new(
                config,
                vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
                &mut bench,
            );
            let mut pre = NoPreLink;
            let compiled = driver.compile(roots, &mut symbols, &mut pre);
            let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
            let stats = driver.cache_stats();
            (compiled, errors, stats)
        };
        finish(compiled, errors, stats, &symbols, bench.marks.clone())
    };
    let serial = run(1);
    assert_eq!(serial.result, "Ok", "{}", serial.errors.join("; "));
    assert!(
        serial
            .units
            .iter()
            .any(|(text, _)| text.contains("pkg.Part")),
        "include fixture not exercised: {:?}",
        serial.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
    assert_same_outcome(&serial, &run(4));
    let _ = std::fs::remove_dir_all(&dir);
}

fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "spark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{public class SystemManager{}}";
    let dir = std::env::temp_dir().join(format!("flex-jobs-gen-stubs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            let _ = std::fs::write(&path, text);
            symbols.define(qname, &path.to_string_lossy());
        }
    }
    symbols.define("spark.components.SkinnableContainer", "framework.swc");
    symbols
}

/// Mixed .as + .mxml sweep (slice 8: MXML supports the split;
/// singleton per-compiler groups still take the serial sweep).
#[test]
fn mixed_sweep_identical() {
    let run = |jobs: usize, counts: &Arc<Counters>| -> Outcome {
        let counting = Counting {
            inner: Box::new(AscAdapter::new().with_strict(false)),
            counts: Arc::clone(counts),
        };
        let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
        let config = CompileConfig {
            conservative: true,
            benchmark_details: 5,
            jobs,
            ..CompileConfig::default()
        };
        let mut bench = RecordingBenchmark::default();
        let mut symbols = stub_symbols();
        let roots = vec![
            Source::inline(
                "pkg/Alpha.as",
                mime::AS,
                "package pkg { public class Alpha { public var x:int; } }".to_string(),
            ),
            Source::inline(
                "Main.mxml",
                mime::MXML,
                "<?xml version=\"1.0\"?><s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>".to_string(),
            ),
        ];
        let (compiled, errors, stats) = {
            let mut driver = Driver::new(
                config,
                vec![&counting as &dyn SubCompiler, &mxml, &swc, &css],
                &mut bench,
            );
            let mut pre = NoPreLink;
            let compiled = driver.compile(roots, &mut symbols, &mut pre);
            let errors: Vec<String> = driver.errors.iter().map(ToString::to_string).collect();
            let stats = driver.cache_stats();
            (compiled, errors, stats)
        };
        finish(compiled, errors, stats, &symbols, bench.marks.clone())
    };
    let counts = Arc::new(Counters::default());
    let serial = run(1, &counts);
    let parallel = run(4, &counts);
    assert_same_outcome(&serial, &parallel);
    // Slice 36: both groups are singletons, whose batch hooks
    // decline by contract, so the sweep now declines before
    // preparing anything (previously the Asc prepare ran and
    // was discarded).
    assert_eq!(
        counts.prepare.load(Ordering::SeqCst),
        0,
        "singleton groups must decline before any prepare work"
    );
}
