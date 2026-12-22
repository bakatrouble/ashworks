//! per-compile hash memoization (incremental.md gap 7):
//! the framework-seeded symbol table is hashed once per table
//! state per compile, never per unit/stage, with byte-identical
//! keys. Guards: warm hits at table scale (incl. the within-
//! compile MXML parse1 seeding mutation), and key drift on any
//! table mutation (`define` insert and equal-size `set_source`
//! replacement alike — both bump the registry generation).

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
    dependencies: Vec<String>,
    dependency_kinds: Vec<String>,
    diagnostics: Vec<String>,
}

fn project(unit: &CompilationUnit) -> Projection {
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
        dependency_kinds: unit
            .deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
    }
}

#[derive(Debug)]
struct Outcome {
    units: Vec<Projection>,
    parse_hits: u64,
    parse_stores: u64,
    gen_hits: u64,
}

/// One compile with a framework-scale seeded table: 3000 synthetic
/// definitions (the memo path must engage by size, not by count of
/// units), plus `extra_defines` through `define` (insert) and
/// `replaced_sources` through `set_source` (equal-size source
/// replacement of an already-seeded definition).
fn run(
    cache: Option<&Path>,
    dirs: &[PathBuf],
    roots: Vec<Source>,
    extra_defines: &[&str],
    replaced_sources: &[&str],
) -> Outcome {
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
    for i in 0..3000 {
        symbols.define_str(&format!("pkg{i}.Klass{i}"), "framework.swc");
    }
    for name in extra_defines {
        symbols.define_str(name, "framework.swc");
    }
    for name in replaced_sources {
        symbols.set_source(&ash_ids::QName::parse_any(name), "replaced.swc");
    }
    let mut pre = NoPreLink;
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let stats = driver.cache_stats();
    Outcome {
        units: link.units.iter().map(project).collect(),
        parse_hits: stats.map_or(0, |s| s.parse_hits),
        parse_stores: stats.map_or(0, |s| s.parse_stores),
        gen_hits: stats.map_or(0, |s| s.hits),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-hash-memo-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

#[test]
fn symbols_memo_hits_and_mutation_misses() {
    let dir = scratch("memo");
    let src = dir.join("src");
    let app = src.join("App.mxml");
    write(
        &app,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[ import sibling.Helper; private var h:Helper; ]]></fx:Script>\
         </s:Application>",
    );
    write(
        &src.join("sibling").join("Helper.as"),
        "package sibling {\npublic class Helper {\npublic function extra():void {}\n}\n}\n",
    );
    let main = src.join("Main.as");
    write(
        &main,
        "package {\nimport sibling.Helper;\npublic class Main {\n\
         public function make():Object { var h:Helper = new Helper(); h.extra(); return h; }\n}\n}\n",
    );
    let cache = dir.join("cache");
    let dirs = std::slice::from_ref(&src);
    let roots = || {
        vec![
            Source::file(app.clone(), mime::MXML),
            Source::file(main.clone(), mime::AS),
        ]
    };
    let cold = run(Some(&cache), dirs, roots(), &[], &[]);
    let unit_count = u64::try_from(cold.units.len()).expect("units");
    assert!(cold.parse_stores >= 2, "both roots stored: {cold:?}");
    // Warm: parse hits for every unit. App's parse1 seeds `Helper`
    // mid-compile (version bump), so Main's parse key must recompute
    // against the seeded table — a stale memo would miss here.
    let warm = run(Some(&cache), dirs, roots(), &[], &[]);
    assert_eq!(warm.parse_hits, unit_count, "warm parse hits all units");
    assert_eq!(warm.units, cold.units, "warm == cold");
    // Generate keys settle after the known cold->warm instability
    // (incremental.md): by the third warm compile every unit hits,
    // proving the memoized keys are the keys entries store under.
    let warm2 = run(Some(&cache), dirs, roots(), &[], &[]);
    assert!(warm2.gen_hits >= 1, "settling warm hits at least one unit");
    let warm3 = run(Some(&cache), dirs, roots(), &[], &[]);
    assert_eq!(warm3.gen_hits, unit_count, "steady warm hits generate");
    assert_eq!(warm3.units, cold.units, "steady warm == cold");
    assert_eq!(warm2.units, cold.units, "steady warm == cold");
    // Mutation via define (version bump): keys drift, parse misses,
    // output equals the clean compile with the same seeded table.
    let clean = run(None, dirs, roots(), &["pkg.NewThing"], &[]);
    let mutated = run(Some(&cache), dirs, roots(), &["pkg.NewThing"], &[]);
    assert_eq!(mutated.parse_hits, 0, "define mutation misses parse");
    assert_eq!(mutated.units, clean.units, "mutated cached == clean");
    // Mutation via equal-size source replacement (generation bump only,
    // no length change): same drift — `pkg0.Klass0` is seeded by the
    // 3000-definition loop above, so replacing its source keeps the
    // map size identical while the symbols hash must move.
    let clean_replaced = run(None, dirs, roots(), &[], &["pkg0.Klass0"]);
    let replaced = run(Some(&cache), dirs, roots(), &[], &["pkg0.Klass0"]);
    assert_eq!(replaced.parse_hits, 0, "replacement misses parse");
    assert_eq!(
        replaced.units, clean_replaced.units,
        "replaced cached == clean"
    );
    // Back to the original table: original entries hit again.
    let restored = run(Some(&cache), dirs, roots(), &[], &[]);
    assert_eq!(restored.parse_hits, unit_count, "restored table hits");
    assert_eq!(restored.units, cold.units, "restored == cold");
}
