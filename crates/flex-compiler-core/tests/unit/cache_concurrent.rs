//! FLEX-4 concurrent-writer safety (cache ops/locking slice): two
//! compiles sharing one incremental cache root concurrently must
//! produce exactly the sequential results — identical outputs, no
//! lost `index.v1` lines, no torn entries — and `prune` must
//! serialize against index writers, wait out a live lock holder,
//! and recover a stale lock left by a killed holder. Oracles are
//! clean (cache-off) compiles of the same fixtures plus direct
//! reads of the on-disk index/entry set.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::time::{Duration, SystemTime};

use flex_compiler_core::{
    AscAdapter, CachePrunePolicy, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter,
    NoPreLink, NullBenchmark, PersistentCache, Source, SourcePath, SubCompiler, SwcAdapter,
    SymbolTable, mime,
};

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    diagnostics: Vec<String>,
}

fn project(unit: &CompilationUnit) -> Projection {
    let mut definitions = unit.definitions.clone();
    definitions.sort();
    Projection {
        bytes: unit.bytes.clone().expect("bytes"),
        definitions,
        diagnostics: unit.diagnostics.clone(),
    }
}

struct Outcome {
    units: Vec<Projection>,
    hits: u64,
    parse_hits: u64,
    stores: u64,
}

/// One real-Driver compile of `roots` (ASC fixtures), optionally
/// against `cache`; `jobs` mirrors the CLI knob.
fn run(cache: Option<&Path>, dirs: &[PathBuf], roots: Vec<Source>, jobs: usize) -> Outcome {
    let dir_strings: Vec<String> = dirs
        .iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect();
    let asc = AscAdapter::new()
        .with_source_path(SourcePath::from_directories(dir_strings.clone(), false));
    let mxml = MxmlAdapter::with_source_path(SourcePath::from_directories(dir_strings, false));
    let (swc, css) = (SwcAdapter::new(), CssAdapter::new());
    let config = CompileConfig {
        incremental_cache_dir: cache.map(Path::to_path_buf),
        incremental_source_path: dirs.to_vec(),
        jobs,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let compilers: Vec<&dyn SubCompiler> = vec![&asc, &mxml, &swc, &css];
    let mut driver = Driver::new(config, compilers, &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let stats = driver.cache_stats();
    Outcome {
        units: link.units.iter().map(project).collect(),
        hits: stats.map_or(0, |s| s.hits),
        parse_hits: stats.map_or(0, |s| s.parse_hits),
        stores: stats.map_or(0, |s| s.stores),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-cache-concurrent-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

/// One side of the shared-cache fixture: `count` independent ASC
/// classes under `dir/<side>/`. Returns (dirs, root paths).
fn side(dir: &Path, name: &str, count: u32) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let src = dir.join(name);
    let mut roots = Vec::new();
    for i in 0..count {
        let class = format!("{name}{i}");
        let path = src.join(format!("{class}.as"));
        write(
            &path,
            &format!(
                "package {{\npublic class {class} {{\npublic function f{i}():void {{}}\n}}\n}}\n"
            ),
        );
        roots.push(path);
    }
    (vec![src], roots)
}

fn sources(roots: &[PathBuf]) -> Vec<Source> {
    roots
        .iter()
        .map(|p| Source::file(p.clone(), mime::AS))
        .collect()
}

/// Names recorded in `index.v1` (first tab-separated field, still
/// escaped; fixture paths need no escaping on unix).
fn index_names(cache: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(cache.join("index.v1")).expect("index");
    text.lines()
        .filter_map(|line| line.split('\t').next().map(str::to_string))
        .collect()
}

/// Two cold compiles released together by a barrier against one
/// shared cache root, so their index read-modify-write sequences
/// genuinely overlap.
fn run_pair_concurrently(
    cache: &Path,
    dirs_first: &[PathBuf],
    roots_first: &[PathBuf],
    dirs_second: &[PathBuf],
    roots_second: &[PathBuf],
) -> (Outcome, Outcome) {
    let barrier = Barrier::new(2);
    std::thread::scope(|scope| {
        let shared_barrier = &barrier;
        let first = scope.spawn(move || {
            shared_barrier.wait();
            run(Some(cache), dirs_first, sources(roots_first), 1)
        });
        let second = scope.spawn(move || {
            shared_barrier.wait();
            run(Some(cache), dirs_second, sources(roots_second), 1)
        });
        (
            first.join().expect("first writer panicked"),
            second.join().expect("second writer panicked"),
        )
    })
}

/// Steady-warm contract for one side at jobs=1 and jobs=4:
/// clean-identical outputs, all generate/parse hits, no stores.
fn assert_steady_warm(
    cache: &Path,
    dirs: &[PathBuf],
    roots: &[PathBuf],
    clean: &[Projection],
    label: &str,
) {
    for jobs in [1_usize, 4] {
        let warm = run(Some(cache), dirs, sources(roots), jobs);
        assert_eq!(warm.units, clean, "warm {label} jobs={jobs}");
        assert_eq!(warm.hits, 6, "warm {label} gen hits jobs={jobs}");
        assert_eq!(warm.parse_hits, 6, "warm {label} parse hits jobs={jobs}");
        assert_eq!(warm.stores, 0, "warm {label} stores jobs={jobs}");
    }
}

#[test]
fn concurrent_compiles_share_cache_without_lost_index_lines() {
    let dir = scratch("two-writers");
    let cache = dir.join("cache");
    let (dirs_a, roots_a) = side(&dir, "Alpha", 6);
    let (dirs_b, roots_b) = side(&dir, "Beta", 6);
    // Cache-off oracles (sequential clean compiles).
    let clean_a = run(None, &dirs_a, sources(&roots_a), 1).units;
    let clean_b = run(None, &dirs_b, sources(&roots_b), 1).units;

    // Sequential baseline on a private cache: a lone cold compile
    // is steady-warm immediately — the concurrent runs below must
    // reach the same steady state against the shared cache.
    let cache_seq = dir.join("cache-seq");
    let _seq_cold = run(Some(&cache_seq), &dirs_a, sources(&roots_a), 1);
    let seq_warm = run(Some(&cache_seq), &dirs_a, sources(&roots_a), 1);
    assert_eq!(seq_warm.units, clean_a, "sequential warm == clean");
    assert_eq!(seq_warm.parse_hits, 6, "sequential warm parse hits");
    assert_eq!(seq_warm.hits, 6, "sequential warm gen hits");

    // Two concurrent cold compiles, disjoint unit sets, one cache root.
    let (out_a, out_b) = run_pair_concurrently(&cache, &dirs_a, &roots_a, &dirs_b, &roots_b);
    assert_eq!(out_a.units, clean_a, "concurrent a == clean");
    assert_eq!(out_b.units, clean_b, "concurrent b == clean");
    assert_eq!(out_a.stores + out_b.stores, 12, "both sides stored");

    // No lost index updates: every stored unit's line survived,
    // whichever compile saved last.
    let expected: BTreeSet<String> = roots_a
        .iter()
        .chain(&roots_b)
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(index_names(&cache), expected, "index union complete");
    let size = PersistentCache::dir_size(&cache);
    assert_eq!(size.generate_entries, 12, "one generate entry per unit");
    // Parsed files may exceed one per unit: units whose
    // preprocess-peek key differs from their parse1-entry key
    // store an alias copy under the peek key as well (see
    // `cache_peek`). The invariant here is no lost entries.
    assert!(
        size.parsed_entries >= 12,
        "every unit's parsed entry present (aliases allowed): {size:?}"
    );
    assert_eq!(size.analyzed_entries, 12, "one analyzed entry per unit");

    // Steady warm afterwards (concurrently written entries intact).
    assert_steady_warm(&cache, &dirs_a, &roots_a, &clean_a, "a");
    assert_steady_warm(&cache, &dirs_b, &roots_b, &clean_b, "b");
}

fn compiled_cache(tag: &str) -> (PathBuf, PathBuf, Vec<PathBuf>, Vec<PathBuf>) {
    let dir = scratch(tag);
    let (dirs, roots) = side(&dir, "Solo", 2);
    let cache = dir.join("cache");
    let cold = run(Some(&cache), &dirs, sources(&roots), 1);
    assert_eq!(cold.stores, 2, "fixture stored");
    (dir, cache, dirs, roots)
}

fn zero_cap() -> CachePrunePolicy {
    CachePrunePolicy {
        max_bytes: Some(0),
        max_age: None,
    }
}

#[test]
fn prune_recovers_stale_lock_from_killed_holder() {
    let (_dir, cache, _dirs, _roots) = compiled_cache("stale");
    // Simulate a holder killed mid-critical-section: the lock file
    // remains with an old mtime. Prune must steal it (not spin
    // forever) and remove its own lock on release.
    let lock = cache.join("cache.lock");
    std::fs::write(&lock, "dead-holder").expect("plant stale lock");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&lock)
        .expect("open stale lock");
    file.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .expect("age stale lock");
    drop(file);
    let report = PersistentCache::prune(&cache, &zero_cap());
    assert!(report.files_removed >= 1, "prune proceeded: {report:?}");
    assert!(!lock.exists(), "stale lock stolen and released");
}

#[test]
fn prune_waits_for_live_lock_holder() {
    let (_dir, cache, _dirs, _roots) = compiled_cache("wait");
    let lock = cache.join("cache.lock");
    std::fs::write(&lock, "live-holder").expect("plant live lock");
    let (tx, rx) = std::sync::mpsc::channel();
    let cache_thread = cache.clone();
    let handle = std::thread::spawn(move || {
        let report = PersistentCache::prune(&cache_thread, &zero_cap());
        let _ = tx.send(report);
    });
    // A fresh lock must block prune (bounded wait, not a steal and
    // not an early no-op): nothing may complete while it stands.
    assert!(
        rx.recv_timeout(Duration::from_millis(500)).is_err(),
        "prune must wait behind a fresh lock"
    );
    std::fs::remove_file(&lock).expect("release holder");
    let report = rx
        .recv_timeout(Duration::from_secs(15))
        .expect("prune completes after release");
    assert!(report.files_removed >= 1, "prune ran after release");
    handle.join().expect("prune thread");
}

#[test]
fn concurrent_prune_and_compile_stay_consistent() {
    let dir = scratch("prune-vs-compile");
    let (dirs, roots) = side(&dir, "Race", 4);
    let cache = dir.join("cache");
    let clean = run(None, &dirs, sources(&roots), 1).units;
    // Prune (zero cap) racing a cold compile against the same root:
    // every interleaving must yield the clean outputs, and the
    // following warm compile must heal to full hits.
    let cache_prune = cache.clone();
    let (racing, _report) = std::thread::scope(|scope| {
        let cache_ref = &cache;
        let dirs_ref = &dirs;
        let roots_ref = &roots;
        let compile = scope.spawn(move || run(Some(cache_ref), dirs_ref, sources(roots_ref), 1));
        let prune = scope.spawn(move || PersistentCache::prune(&cache_prune, &zero_cap()));
        (
            compile.join().expect("compile panicked"),
            prune.join().expect("prune panicked"),
        )
    });
    assert_eq!(racing.units, clean, "racing compile == clean");
    // Whatever the prune managed to delete, the next compile heals
    // by re-storing; the one after is steady-state all hits.
    let warm = run(Some(&cache), &dirs, sources(&roots), 1);
    assert_eq!(warm.units, clean, "post-race warm == clean");
    let warm2 = run(Some(&cache), &dirs, sources(&roots), 4);
    assert_eq!(warm2.units, clean, "second warm == clean");
    assert_eq!(warm2.hits, 4, "healed generate hits");
    assert_eq!(warm2.parse_hits, 4, "healed parse hits");
    assert_eq!(warm2.stores, 0, "steady warm stores nothing");
}
