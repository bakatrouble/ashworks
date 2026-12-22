//! SWC library digest framing: every key frames the
//! whole-file content hash of each distinct `.swc` census origin
//! (`cache_probe::census_origins_hash`, `.swc`-only for the
//! parse/analyze/generate keys), so any SWC byte change — even a
//! body-only change behind an identical catalog and identical
//! member names — misses instead of stale-hitting. This is the
//! port's analogue of Java's SWC validity gate
//! (`SwcChecksums.java:47-58`: per-definition signature
//! checksums + per-file mtimes, gated at `Mxmlc.java:233`);
//! content hashing is strictly stronger (and over-invalidates
//! body-only changes the Java signature gate would keep —
//! cost, never correctness).

use std::io::Write as _;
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
    analyze_hits: u64,
    gen_hits: u64,
}

fn run(
    cache: Option<&Path>,
    dirs: &[PathBuf],
    seed: &[(&str, String)],
    roots: Vec<Source>,
) -> Result<Outcome, String> {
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
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let compilers: Vec<&dyn SubCompiler> = vec![&asc, &mxml, &swc, &css];
    let mut driver = Driver::new(config, compilers, &mut bench);
    let mut symbols = SymbolTable::default();
    for (qname, origin) in seed {
        symbols.define_str(qname, origin);
    }
    let mut pre = NoPreLink;
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(link) => {
            let stats = driver.cache_stats();
            Ok(Outcome {
                units: link.units.iter().map(project).collect(),
                parse_hits: stats.map_or(0, |s| s.parse_hits),
                analyze_hits: stats.map_or(0, |s| s.analyze_hits),
                gen_hits: stats.map_or(0, |s| s.hits),
            })
        }
        Err(err) => Err(format!("{err}")),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-swcdigest-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

fn wrap_abc_in_swf(abc: &[u8]) -> Vec<u8> {
    let mut payload = vec![0, 0, 0, 0];
    payload.extend_from_slice(b"widgets/greet\0");
    payload.extend_from_slice(abc);
    let mut body = vec![0, 0, 24];
    body.extend_from_slice(&1u16.to_le_bytes());
    body.extend_from_slice(&((82u16 << 6) | 63).to_le_bytes());
    body.extend_from_slice(&u32::try_from(payload.len()).expect("tiny").to_le_bytes());
    body.extend_from_slice(&payload);
    body.extend_from_slice(&0u16.to_le_bytes());
    let mut swf = b"FWS".to_vec();
    swf.push(9);
    swf.extend_from_slice(&u32::try_from(8 + body.len()).expect("tiny").to_le_bytes());
    swf.extend_from_slice(&body);
    swf
}

/// Build a one-script SWC whose catalog and member names stay
/// fixed while the ABC body varies. Zip timestamps are pinned
/// (DOS epoch) so only the payload bytes move between builds.
fn build_widgets_swc(path: &Path, class_src: &str) {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Greet.as", mime::AS, class_src)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile widgets source");
    let abc = link.units[0].generated.bytes().expect("abc bytes").to_vec();
    let file = std::fs::File::create(path).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts =
        zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    zip.start_file("catalog.xml", opts).expect("catalog");
    zip.write_all(b"<?xml version=\"1.0\" encoding=\"utf-8\"?><swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\"><versions><swc version=\"1.2\" /></versions><libraries><library path=\"library.swf\"><script name=\"widgets/greet\" mod=\"1\" signatureChecksum=\"2\"><def id=\"widgets:greet\" /></script></library></libraries></swc>").expect("catalog bytes");
    zip.start_file("library.swf", opts).expect("library");
    zip.write_all(&wrap_abc_in_swf(&abc))
        .expect("library bytes");
    zip.finish().expect("finish swc");
}

fn greet_class(body: &str) -> String {
    format!(
        "package widgets {{\npublic class greet {{\n\
         public function make():String {{ return {body}; }}\n}}\n}}\n"
    )
}

#[test]
fn swc_body_only_swap_misses_via_digest_framing_and_matches_clean() {
    let dir = scratch("body");
    let src = dir.join("src");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::create_dir_all(&lib).expect("lib");
    let main = src.join("Main.as");
    write(
        &main,
        "package {\nimport widgets.greet;\npublic class Main {\n\
         public function run():Object { var g:greet = new greet(); return g.make(); }\n}\n}\n",
    );
    let swc = lib.join("widgets.swc");
    let seed = vec![("widgets.greet", swc.to_string_lossy().into_owned())];
    let cache = dir.join("cache");
    let roots = || vec![Source::file(main.clone(), mime::AS)];
    let dirs = std::slice::from_ref(&src);

    build_widgets_swc(&swc, &greet_class("\"v1\""));
    let v1_bytes = std::fs::read(&swc).expect("v1 swc");
    let cold = run(Some(&cache), dirs, &seed, roots()).expect("cold compiles");
    let warm = run(Some(&cache), dirs, &seed, roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1, "warm parse hit established");
    assert_eq!(warm.gen_hits, 1, "warm generate hit established");
    assert_eq!(warm.units, cold.units);

    // Body-only swap: identical catalog, identical member
    // names/types, different method body bytes.
    build_widgets_swc(&swc, &greet_class("\"v2-body-changed\""));
    let v2_bytes = std::fs::read(&swc).expect("v2 swc");
    assert_ne!(v1_bytes, v2_bytes, "sensitivity: SWC bytes moved");
    let clean = run(None, dirs, &seed, roots()).expect("clean v2 compiles");
    let cached = run(Some(&cache), dirs, &seed, roots()).expect("cached v2 compiles");
    assert_eq!(cached.units, clean.units, "body-swap cached == clean");
    assert_eq!(
        cached.gen_hits, 0,
        "digest framing misses generate on any SWC byte change"
    );
    assert_eq!(
        cached.parse_hits, 0,
        "digest framing misses parse on any SWC byte change"
    );
    assert_eq!(
        cached.analyze_hits, 0,
        "digest framing misses analyze on any SWC byte change"
    );

    // Swap back: the v1 entries hit again (content-keyed).
    build_widgets_swc(&swc, &greet_class("\"v1\""));
    assert_eq!(
        std::fs::read(&swc).expect("v1 swc again"),
        v1_bytes,
        "pinned-zip rebuild is byte-identical"
    );
    let back = run(Some(&cache), dirs, &seed, roots()).expect("cached back compiles");
    assert_eq!(back.units, cold.units, "swap-back == cold v1");
    assert_eq!(back.gen_hits, 1, "swap-back hits the v1 generate entry");
}
