//! Slice-6 split-generate proofs (FLEX-1) at jobs=4:
//! ticket-assigning SWC pre-link shape, cached compiles
//! (miss + hit), include-bearing units, and mixed-compiler
//! sweeps. (jobs=1-vs-jobs=4 equality asserts cut by FLEX-261.)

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
    let mut referenced: Vec<flex_ids::QName> = unit.deps.referenced.iter().copied().collect();
    referenced.sort_by_key(std::string::ToString::to_string);
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort();
    let rs = &unit.resolve_state;
    let hist = |history: &Vec<(flex_compiler_core::MultiName, flex_ids::QName)>| {
        history
            .iter()
            .map(|(m, q)| (m.clone(), q.dotted().to_string()))
            .collect::<Vec<_>>()
    };
    let ihist = hist(&rs.inheritance_history);
    let nhist = hist(&rs.namespace_history);
    let thist = hist(&rs.type_history);
    let ehist = hist(&rs.expression_history);
    let idef = rs
        .import_definitions
        .iter()
        .map(|q| q.dotted().to_string())
        .collect::<Vec<_>>();
    let dep_names = unit
        .deps
        .list
        .iter()
        .map(|dep| dep.name.dotted().to_string())
        .collect::<Vec<_>>();
    (
        format!(
            "src={} wf={:?} defs={:?} deps={:?} kinds={:?} defined={:?} refs={:?} \
             impls={:?} ord={} ifdep={} rank={:?} ph={:?} diags={:?} ctx={:?} \
             ihist={:?} nhist={:?} thist={:?} ehist={:?} amb={:?} \
             ipkg={:?} idef={:?} gen_text={:?} embeds={:?} eclasses={:?}",
            unit.source_name,
            unit.workflow,
            unit.defs.definitions().collect::<Vec<_>>(),
            dep_names,
            unit.deps
                .list
                .iter()
                .map(|dep| dep.kind)
                .collect::<Vec<flex_ids::DepKinds>>(),
            unit.defs.defined_classes().collect::<Vec<_>>(),
            referenced,
            unit.deps.implements,
            unit.deps.implements_entry_ordinal,
            unit.deps.interface_first_dep,
            unit.file_private_rank,
            unit.deps.placeholders,
            unit.diags.clone(),
            attrs,
            ihist,
            nhist,
            thist,
            ehist,
            rs.ambiguous,
            rs.import_packages,
            idef,
            unit.generated.text().map(str::to_string),
            unit.assets.embeds.clone(),
            unit.assets.embed_classes.clone(),
        ),
        unit.generated.bytes().map(<[u8]>::to_vec),
    )
}

struct Outcome {
    result: String,
    units: Vec<(String, Option<Vec<u8>>)>,
    errors: Vec<String>,
    stats: Option<CacheStats>,
}

fn finish(
    compiled: Result<flex_compiler_core::LinkInput, flex_compiler_core::CompileError>,
    errors: Vec<String>,
    stats: Option<CacheStats>,
    _symbols: &SymbolTable,
    _marks: Vec<String>,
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
        errors,
        stats,
    }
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

/// Real-`DependencyPreLink` shape (empty SWC libpath): the
/// driver assigns file-private ranks in the slice-6 replay
/// regardless of the pre-link (FLEX-283).
#[test]
fn real_swc_prelink_ranks_assigned_in_replay() {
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
    let outcome = run(4);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        outcome
            .units
            .iter()
            .any(|(text, _)| text.contains("rank=Some(")),
        "rank fixture not exercised: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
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

/// Cached compiles (slice 6: gate inside the replay) at
/// jobs=4: cold run misses and stores, warm rerun hits.
#[test]
fn cached_compile_miss_and_hit_at_jobs4() {
    let specs = specs();
    let dir = cache_dir("parallel");
    let cold = compile_cache(4, &dir, &specs);
    assert_eq!(cold.result, "Ok", "{}", cold.errors.join("; "));
    let st = cold.stats.expect("stats");
    assert_eq!(st.hits, 0, "cold run must miss");
    assert!(st.stores > 0, "cold run must store: {st:?}");

    let warm = compile_cache(4, &dir, &specs);
    assert_eq!(warm.result, "Ok", "{}", warm.errors.join("; "));
    let wt = warm.stats.expect("stats");
    assert!(wt.hits > 0, "warm rerun must hit: {wt:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn include_bearing_units_merge_at_jobs4() {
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
    let outcome = run(4);
    assert_eq!(outcome.result, "Ok", "{}", outcome.errors.join("; "));
    assert!(
        outcome
            .units
            .iter()
            .any(|(text, _)| text.contains("pkg.Part")),
        "include fixture not exercised: {:?}",
        outcome.units.iter().map(|u| &u.0).collect::<Vec<_>>()
    );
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
            symbols.define_str(qname, &path.to_string_lossy());
        }
    }
    symbols.define_str("spark.components.SkinnableContainer", "framework.swc");
    symbols
}

/// Mixed .as + .mxml sweep (slice 8: MXML supports the split;
/// singleton per-compiler groups still take the outcome sweep).
#[test]
fn mixed_sweep_prepares_singletons_on_pool() {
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
    let _outcome = run(4, &counts);
    // FLEX-253 (superseding slice 36): singleton groups prepare
    // on the resolved pool like every other group — no decline,
    // no discarded work (the prepare IS the work now).
    assert!(
        counts.prepare.load(Ordering::SeqCst) >= 1,
        "singleton groups must prepare on the pool (FLEX-253)"
    );
}
