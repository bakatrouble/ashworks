//! Serde cache-format robustness: truncated,
//! trailing-garbage, bit-corrupted, and pre-serde (old-magic)
//! entries all decode to a miss — never a panic, never a stale
//! hit — recompile to the clean output, and heal so the next
//! run hits again. The payload mutations run over every entry
//! file in `entries/` + `parsed/` (+ `analyzed/` when present).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, NullBenchmark, SwcAdapter};
use ash_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SourcePath, SubCompiler, SymbolTable, mime,
};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    diagnostics: Vec<String>,
}

fn project(unit: &CompilationUnit) -> Projection {
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
    }
}

#[derive(Debug)]
struct Outcome {
    units: Vec<Projection>,
    parse_hits: u64,
    parse_stores: u64,
    definitions: HashMap<ash_ids::QName, ash_ids::Symbol>,
}

fn run(cache: Option<&Path>, dirs: &[PathBuf], roots: Vec<Source>) -> Outcome {
    let dir_strings: Vec<String> = dirs
        .iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect();
    let asc = AscAdapter::new();
    let mxml = MxmlAdapter::with_source_path(SourcePath::from_directories(dir_strings, false));
    let (swc, css) = (SwcAdapter::new(), CssAdapter::new());
    let config = CompileConfig {
        incremental_cache_dir: cache.map(Path::to_path_buf),
        incremental_source_path: dirs.to_vec(),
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
    let stats = driver.cache_stats().expect("cache on");
    Outcome {
        units: link.units.iter().map(project).collect(),
        parse_hits: stats.parse_hits,
        parse_stores: stats.parse_stores,
        definitions: symbols.definitions().clone(),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-cache-format-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

const APP: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>";

/// Seed a cache with one cold compile of a single-unit MXML app;
/// returns `(src_dir, cache_dir, cold_outcome)` after proving a
/// warm run hits.
fn seeded(tag: &str) -> (PathBuf, PathBuf, Outcome) {
    let dir = scratch(tag);
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src dir");
    let app = src.join("App.mxml");
    std::fs::write(&app, APP).expect("write app");
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let dirs = || vec![src.clone()];
    let cold = run(Some(&cache), &dirs(), roots());
    assert_eq!(cold.parse_stores, 1, "cold stores one parsed entry");
    let warm = run(Some(&cache), &dirs(), roots());
    assert_eq!(warm.parse_hits, 1, "warm run hits before mutation");
    assert_eq!(warm.units, cold.units, "warm == cold");
    (src, cache, cold)
}

fn entry_files(cache: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for sub in ["entries", "parsed", "analyzed"] {
        let Ok(read) = std::fs::read_dir(cache.join(sub)) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "bin") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn mutate_all(cache: &Path, mutate: impl Fn(&mut Vec<u8>)) -> usize {
    let files = entry_files(cache);
    assert!(!files.is_empty(), "seeded cache has entries");
    for path in &files {
        let mut bytes = std::fs::read(path).expect("read entry");
        mutate(&mut bytes);
        std::fs::write(path, &bytes).expect("write mutated entry");
    }
    files.len()
}

/// After `mutate` corrupts every seeded entry: the next run
/// misses, recompiles to the cold output, and heals (the run
/// after hits again).
fn assert_miss_heals(tag: &str, mutate: impl Fn(&mut Vec<u8>)) {
    let (src, cache, cold) = seeded(tag);
    mutate_all(&cache, mutate);
    let app = src.join("App.mxml");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let dirs = || vec![src.clone()];
    let healed = run(Some(&cache), &dirs(), roots());
    assert_eq!(healed.parse_hits, 0, "mutated entries miss");
    assert_eq!(healed.units, cold.units, "healed output == cold output");
    assert_eq!(
        healed.definitions, cold.definitions,
        "healed symbols == cold symbols"
    );
    let warm = run(Some(&cache), &dirs(), roots());
    assert_eq!(warm.parse_hits, 1, "healed entries hit again");
    assert_eq!(warm.units, cold.units, "rewarm output == cold output");
}

#[test]
fn truncated_entries_miss_and_heal() {
    assert_miss_heals("truncate", |bytes| bytes.truncate(bytes.len() / 2));
}

#[test]
fn trailing_garbage_entries_miss_and_heal() {
    assert_miss_heals("trailing", |bytes| bytes.extend_from_slice(b"garbage"));
}

#[test]
fn bit_corrupted_entries_miss_and_heal() {
    assert_miss_heals("bitflip", |bytes| {
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0xFF;
    });
}

#[test]
fn old_magic_entries_miss_and_heal() {
    // Pre-serde headers per kind: old magics with old versions.
    assert_miss_heals("oldmagic", |bytes| {
        let (magic, version): (&[u8; 8], u32) = if bytes[..8] == *b"FLXGEN01" {
            (b"FLXCACHE", 4)
        } else if bytes[..8] == *b"FLXPAR01" {
            (b"FLXPARSE", 4)
        } else if bytes[..8] == *b"FLXANL01" {
            (b"FLXANLYZ", 1)
        } else {
            panic!("unexpected entry magic: {:?}", &bytes[..8]);
        };
        bytes[..8].copy_from_slice(magic);
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
    });
}

#[test]
fn empty_and_tiny_entries_miss_and_heal() {
    assert_miss_heals("tiny", |bytes| bytes.truncate(3));
}
