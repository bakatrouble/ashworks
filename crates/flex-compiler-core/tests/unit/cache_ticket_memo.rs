//! Slice-14 ticket-simulation snapshot memo (incremental.md):
//! `DependencyPreLink::assign_file_private_tickets` is a pure
//! function of the graph input snapshot, so per-compile calls on an
//! unchanged snapshot reuse one simulation. Guards: warm cached
//! compiles with a ticket-assigning pre-link stay output-identical to
//! clean compiles and hit identically across jobs values, and a
//! graph-relevant mutation invalidates the memo with results equal
//! to a fresh simulation.

use std::path::{Path, PathBuf};

use flex_compiler_core::{
    AscAdapter, CacheStats, CompilationUnit, CompileConfig, CompilerContext, CssAdapter,
    DependencyPreLink, Driver, GeneratedKind, MxmlAdapter, NullBenchmark, PreLink, Source,
    SourcePath, SubCompiler, SwcAdapter, SwcLibpath, SymbolTable, UnitResolveState, Workflow, mime,
};

#[derive(Debug, PartialEq)]
struct UnitView {
    name: String,
    workflow: Workflow,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    dependency_kinds: Vec<String>,
    ticket: Option<u32>,
    generated_text: Option<String>,
    bytes: Option<Vec<u8>>,
}

fn view(unit: &CompilationUnit) -> UnitView {
    UnitView {
        name: unit.source_name.clone(),
        workflow: unit.workflow,
        definitions: unit.definitions.clone(),
        dependencies: unit.dependencies.clone(),
        dependency_kinds: unit.dependency_kinds.clone(),
        ticket: unit.file_private_ticket,
        generated_text: unit.generated_text.clone(),
        bytes: unit.bytes.clone(),
    }
}

#[derive(Debug, PartialEq)]
struct Outcome {
    result: String,
    units: Vec<UnitView>,
    stats: Option<CacheStats>,
}

fn run(cache: Option<&Path>, jobs: usize, specs: &[(&str, String)]) -> Outcome {
    let asc = AscAdapter::new().with_strict(false);
    let (mxml, css, swc) = (MxmlAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let config = CompileConfig {
        jobs,
        incremental_cache_dir: cache.map(Path::to_path_buf),
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut symbols = SymbolTable::default();
    let roots: Vec<Source> = specs
        .iter()
        .map(|(name, text)| Source::inline(*name, mime::AS, text.clone()))
        .collect();
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let mut driver = Driver::new(
        config,
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let compiled = driver.compile(roots, &mut symbols, &mut pre);
    let stats = driver.cache_stats();
    match compiled {
        Ok(link) => Outcome {
            result: "Ok".to_string(),
            units: link.units.iter().map(view).collect(),
            stats,
        },
        Err(error) => Outcome {
            result: format!("Err({error})"),
            units: Vec::new(),
            stats,
        },
    }
}

fn cache_dir(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("flex-ticket-memo-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn specs() -> Vec<(&'static str, String)> {
    vec![
        (
            "pkg/Alpha.as",
            "package pkg { public class Alpha { public var x:int; } }".to_string(),
        ),
        (
            "pkg/Beta.as",
            "package pkg { public class Beta extends Alpha { public var other:Alpha; } }"
                .to_string(),
        ),
        (
            "pkg/Theta.as",
            "package pkg { public final class Theta extends Beta {} }".to_string(),
        ),
        (
            "Zeta.as",
            "package { public class Zeta { public var z:String; } }".to_string(),
        ),
    ]
}

fn entry_count(cache: &Path) -> usize {
    std::fs::read_dir(cache.join("entries")).map_or(0, |read| read.flatten().count())
}

#[test]
fn warm_cached_compile_with_tickets_matches_clean() {
    let specs = specs();
    let clean1 = run(None, 1, &specs);
    let clean4 = run(None, 4, &specs);
    assert_eq!(clean1.result, "Ok");
    assert_eq!(clean1, clean4, "clean jobs=1 == clean jobs=4");
    assert!(
        clean1.units.iter().any(|unit| unit.ticket.is_some()),
        "ticket-assigning pre-link must mint tickets"
    );
    for jobs in [1, 4] {
        let cache = cache_dir("warm");
        let cold = run(Some(&cache), jobs, &specs);
        assert_eq!(cold.result, "Ok");
        assert_eq!(cold.units, clean1.units, "cold jobs={jobs} == clean");
        let cold_stats = cold.stats.expect("cache stats");
        assert!(cold_stats.hits < cold_stats.stores, "cold run misses");
        assert!(cold_stats.stores > 0, "cold run stores");
        let entries = entry_count(&cache);
        // First warm round must hit every unit (inc4b re-audit: the
        // pre-key-stability cold->warm settling round is gone, so no
        // settle tolerance here).
        let warm = run(Some(&cache), jobs, &specs);
        let stats = warm.stats.expect("cache stats");
        // Gated units exclude the `_framework_version` pseudo-unit
        // appended by `post_run` (never reaches a stage gate).
        let gated = u64::try_from(
            warm.units
                .iter()
                .filter(|u| u.name != "_framework_version")
                .count(),
        )
        .expect("gated");
        assert_eq!(
            stats.hits, gated,
            "first warm hits all (jobs={jobs}): {stats:?}"
        );
        assert_eq!(stats.stores, 0, "warm stores nothing: {stats:?}");
        assert_eq!(entry_count(&cache), entries, "warm creates no entries");
        assert_eq!(warm.units, clean1.units, "warm jobs={jobs} == clean");
        assert_eq!(warm.result, "Ok");
        let _ = std::fs::remove_dir_all(&cache);
    }
}

fn direct_unit(name: &str, defined: &[&str], dependencies: &[(&str, &str)]) -> CompilationUnit {
    let mut unit = CompilationUnit {
        source_name: name.to_string(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: defined.iter().map(|def| (*def).to_string()).collect(),
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diagnostics: Vec::new(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        parse_probes: Vec::new(),
        file_includes: Vec::new(),
        generated_kind: GeneratedKind::None,
        file_private_ticket: None,
        resolve_state: UnitResolveState::default(),
    };
    for (dep, kind) in dependencies {
        if kind.is_empty() {
            unit.add_dependency((*dep).to_string());
        } else {
            unit.add_dependency_kinded((*dep).to_string(), kind);
        }
    }
    unit
}

fn fresh_assign(units: &[CompilationUnit], idx: usize) -> Option<u32> {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    PreLink::set_initial_sources(&mut pre, &["Main.as".to_string(), "Helper.as".to_string()]);
    let mut copy = units.to_vec();
    PreLink::assign_file_private_tickets(&mut pre, &mut copy, idx, 1000);
    copy[idx].file_private_ticket
}

#[test]
fn ticket_memo_invalidates_on_graph_input_mutation() {
    let mut units = vec![
        direct_unit("Main.as", &["Main"], &[]),
        direct_unit("Helper.as", &["Helper"], &[]),
    ];
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    PreLink::set_initial_sources(&mut pre, &["Main.as".to_string(), "Helper.as".to_string()]);
    for idx in 0..units.len() {
        PreLink::assign_file_private_tickets(&mut pre, &mut units, idx, 1000);
        assert_eq!(
            units[idx].file_private_ticket,
            fresh_assign(&units, idx),
            "memo result equals fresh simulation for unit {idx}"
        );
    }
    let before: Vec<Option<u32>> = units.iter().map(|u| u.file_private_ticket).collect();
    assert!(
        before.iter().any(Option::is_some),
        "initial shape must mint tickets: {before:?}"
    );
    // Graph-relevant mutation: Main now depends on Helper (inheritance
    // edge), changing readiness/mint order in a fresh simulation.
    units[0].add_dependency_kinded("Helper".to_string(), "i");
    for idx in 0..units.len() {
        PreLink::assign_file_private_tickets(&mut pre, &mut units, idx, 1000);
        assert_eq!(
            units[idx].file_private_ticket,
            fresh_assign(&units, idx),
            "mutated snapshot recomputes for unit {idx}"
        );
    }
    let after: Vec<Option<u32>> = units.iter().map(|u| u.file_private_ticket).collect();
    assert_ne!(
        before, after,
        "mutation must change at least one ticket (proves recompute)"
    );
}
