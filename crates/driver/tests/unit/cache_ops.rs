//! cache ops (incremental.md gap 5): on-disk size
//! accounting and bounded pruning over the existing layout.
//! Oracles are independent `read_dir` scans of the fixture
//! directories; policy precision uses dummy `*.bin` files with
//! controlled sizes/mtimes, integration uses a real compile.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{
    CacheDirSize, CachePrunePolicy, Driver, NullBenchmark, PersistentCache, SwcAdapter,
};
use ash_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SourcePath, SubCompiler, SymbolTable, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    diagnostics: Vec<String>,
}

fn project(unit: &CompilationUnit) -> Projection {
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
    }
}

#[derive(Debug)]
struct Outcome {
    units: Vec<Projection>,
    parse_hits: u64,
    parse_stores: u64,
}

fn run(cache: Option<&Path>, dirs: &[PathBuf], roots: Vec<Source>) -> Outcome {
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
        jobs: 1,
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
        parse_hits: stats.map_or(0, |s| s.parse_hits),
        parse_stores: stats.map_or(0, |s| s.parse_stores),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-cache-ops-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

/// Independent oracle: (count, bytes) of `*.bin` directly under `sub`.
fn scan_bin(dir: &Path, sub: &str) -> (u64, u64) {
    let mut count = 0u64;
    let mut bytes = 0u64;
    if let Ok(read) = std::fs::read_dir(dir.join(sub)) {
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "bin") {
                count += 1;
                bytes += entry.metadata().expect("meta").len();
            }
        }
    }
    (count, bytes)
}

fn dummy_bin(dir: &Path, sub: &str, name: &str, bytes: usize, mtime: SystemTime) -> PathBuf {
    let path = dir.join(sub).join(name);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(&path, vec![7u8; bytes]).expect("dummy");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open dummy");
    file.set_modified(mtime).expect("set mtime");
    path
}

fn set_mtime(path: &Path, mtime: SystemTime) {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open");
    file.set_modified(mtime).expect("set mtime");
}

/// Real-compile fixture: Main.as over a Helper sibling (ASC gains
/// parse + analyze + generate entries in one compile).
fn compiled_cache(tag: &str) -> (PathBuf, PathBuf, Vec<PathBuf>, Outcome) {
    let dir = scratch(tag);
    let src = dir.join("src");
    let main = src.join("Main.as");
    write(
        &main,
        "package {\npublic class Main {\n\
         public function make():Object { var h:Helper = new Helper(); h.extra(); return h; }\n}\n}\n",
    );
    write(
        &src.join("Helper.as"),
        "package {\npublic class Helper {\npublic function extra():void {}\n}\n}\n",
    );
    let other = src.join("Other.as");
    write(
        &other,
        "package {\npublic class Other {\n\
         public function make():Object { var h:Helper = new Helper(); return h; }\n}\n}\n",
    );
    let cache = dir.join("cache");
    let dirs = vec![src];
    let roots = vec![main, other];
    let cold = run(
        Some(&cache),
        &dirs,
        roots
            .clone()
            .into_iter()
            .map(|p| Source::file(p, mime::AS))
            .collect(),
    );
    assert!(cold.parse_stores >= 1, "cold stored parse entries");
    (dir, cache, dirs.into_iter().collect(), cold)
}

fn root_sources(dirs: &[PathBuf]) -> Vec<Source> {
    vec![
        Source::file(dirs[0].join("Main.as"), mime::AS),
        Source::file(dirs[0].join("Other.as"), mime::AS),
    ]
}

#[test]
fn dir_size_matches_on_disk_layout() {
    let (_dir, cache, dirs, _cold) = compiled_cache("size");
    let size = PersistentCache::dir_size(&cache);
    assert_eq!(
        (size.generate_entries, size.generate_bytes),
        scan_bin(&cache, "entries"),
        "generate accounting == scan"
    );
    assert_eq!(
        (size.parsed_entries, size.parsed_bytes),
        scan_bin(&cache, "parsed"),
        "parsed accounting == scan"
    );
    assert_eq!(
        (size.analyzed_entries, size.analyzed_bytes),
        scan_bin(&cache, "analyzed"),
        "analyzed accounting == scan"
    );
    assert_eq!(
        size.index_bytes,
        std::fs::metadata(cache.join("index.v1"))
            .expect("index")
            .len(),
        "index bytes == file size"
    );
    assert_eq!(
        size.entry_bytes(),
        size.generate_bytes + size.parsed_bytes + size.analyzed_bytes
    );
    assert_eq!(size.total_bytes(), size.entry_bytes() + size.index_bytes);
    assert_eq!(
        size.entries(),
        size.generate_entries + size.parsed_entries + size.analyzed_entries
    );
    assert!(size.entries() >= 2, "real entries present: {size:?}");
    let missing = PersistentCache::dir_size(&cache.join("does-not-exist"));
    assert_eq!(
        missing,
        CacheDirSize::default(),
        "missing dir reports zeros"
    );
    let _ = dirs;
}

#[test]
fn prune_unbounded_and_zero_cap() {
    let (_dir, cache, dirs, cold) = compiled_cache("zero");
    let before = PersistentCache::dir_size(&cache);
    let report = PersistentCache::prune(&cache, &CachePrunePolicy::default());
    assert_eq!(report.files_removed, 0, "unbounded removes nothing");
    assert_eq!(report.size_after, before);
    let zero = PersistentCache::prune(
        &cache,
        &CachePrunePolicy {
            max_bytes: Some(0),
            max_age: None,
        },
    );
    assert_eq!(zero.files_removed, before.entries(), "zero cap removes all");
    assert_eq!(zero.removed_bytes, before.entry_bytes());
    assert_eq!(zero.size_after.entries(), 0);
    assert_eq!(zero.size_after.entry_bytes(), 0);
    let index = std::fs::read_to_string(cache.join("index.v1")).expect("index");
    assert!(index.is_empty(), "index rewritten empty: {index:?}");
    // Removed entries miss and heal: outputs identical to cold.
    let warm = run(Some(&cache), &dirs, root_sources(&dirs));
    assert_eq!(warm.parse_hits, 0, "pruned entries miss parse");
    assert!(warm.parse_stores >= 1, "healed by re-storing");
    assert_eq!(warm.units, cold.units, "healed == cold");
}

#[test]
fn prune_oldest_first_under_size_cap() {
    let dir = scratch("oldest");
    let cache = dir.join("cache");
    let now = SystemTime::now();
    let oldest = dummy_bin(
        &cache,
        "entries",
        "aaaaaaaaaaaaaaa1.bin",
        100,
        now - Duration::from_secs(300),
    );
    dummy_bin(
        &cache,
        "parsed",
        "aaaaaaaaaaaaaaa2.bin",
        200,
        now - Duration::from_secs(200),
    );
    let newest = dummy_bin(
        &cache,
        "analyzed",
        "aaaaaaaaaaaaaaa3.bin",
        300,
        now - Duration::from_secs(100),
    );
    // Total 600; cap 300 removes oldest (100) then next (200).
    let report = PersistentCache::prune(
        &cache,
        &CachePrunePolicy {
            max_bytes: Some(300),
            max_age: None,
        },
    );
    assert_eq!(report.files_removed, 2);
    assert_eq!(report.removed_bytes, 300);
    assert_eq!(report.size_after.entry_bytes(), 300);
    assert_eq!(report.size_after.entries(), 1);
    assert!(!oldest.exists(), "oldest evicted");
    assert!(newest.exists(), "newest survives");
}

#[test]
fn prune_max_age_expires_only_old() {
    let dir = scratch("age");
    let cache = dir.join("cache");
    let now = SystemTime::now();
    let old = dummy_bin(
        &cache,
        "entries",
        "bbbbbbbbbbbbbbb1.bin",
        10,
        now - Duration::from_secs(7200),
    );
    let fresh = dummy_bin(&cache, "parsed", "bbbbbbbbbbbbbbb2.bin", 10, now);
    let report = PersistentCache::prune(
        &cache,
        &CachePrunePolicy {
            max_bytes: None,
            max_age: Some(Duration::from_secs(3600)),
        },
    );
    assert_eq!(report.files_removed, 1);
    assert!(!old.exists(), "expired evicted");
    assert!(fresh.exists(), "fresh survives");
    assert_eq!(report.size_after.entries(), 1);
}

#[test]
fn prune_drops_only_pruned_index_lines() {
    let (_dir, cache, _dirs, _cold) = compiled_cache("index");
    let index_before = std::fs::read_to_string(cache.join("index.v1")).expect("index");
    let lines: Vec<&str> = index_before.lines().collect();
    assert!(lines.len() >= 2, "index lines: {lines:?}");
    let victim_key = lines[0].split('\t').nth(1).expect("key field");
    let victim = cache.join("entries").join(format!("{victim_key}.bin"));
    assert!(victim.exists(), "victim entry exists");
    let now = SystemTime::now();
    set_mtime(&victim, now - Duration::from_secs(7200));
    for sub in ["entries", "parsed", "analyzed"] {
        if let Ok(read) = std::fs::read_dir(cache.join(sub)) {
            for entry in read.flatten() {
                let path = entry.path();
                if path != victim && path.extension().is_some_and(|e| e == "bin") {
                    set_mtime(&path, now);
                }
            }
        }
    }
    let report = PersistentCache::prune(
        &cache,
        &CachePrunePolicy {
            max_bytes: None,
            max_age: Some(Duration::from_secs(3600)),
        },
    );
    assert_eq!(report.files_removed, 1, "only the aged entry removed");
    assert!(!victim.exists());
    let index_after = std::fs::read_to_string(cache.join("index.v1")).expect("index");
    let after: Vec<&str> = index_after.lines().collect();
    assert_eq!(after.len(), lines.len() - 1, "one line dropped");
    assert!(
        !after
            .iter()
            .any(|l| l.split('\t').nth(1) == Some(victim_key)),
        "victim line gone: {after:?}"
    );
    for line in &lines[1..] {
        assert!(after.contains(line), "survivor kept: {line}");
    }
}
