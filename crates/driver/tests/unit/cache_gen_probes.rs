//! generate-key probe regressions: deps_refresh and
//! analyze catalog probes must not replay stale edges on sibling/SWC drift.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, NullBenchmark, SwcAdapter};
use ash_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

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
    analyze_hits: u64,
    gen_hits: u64,
}

fn run(
    cache: Option<&Path>,
    dirs: &[PathBuf],
    seed: &[(&str, String)],
    jobs: usize,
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
        jobs,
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
                parse_stores: stats.map_or(0, |s| s.parse_stores),
                analyze_hits: stats.map_or(0, |s| s.analyze_hits),
                gen_hits: stats.map_or(0, |s| s.hits),
            })
        }
        Err(err) => Err(format!("{err}")),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-gen-{tag}-{}-{n}", std::process::id()));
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
fn metadata_type_sibling_appears_after_cached_build() {
    // deps_refresh scrapes `[Event(type="Helper")]` from generated
    // code; the edge is kept only when the catalog knows `Helper`.
    let dir = scratch("meta");
    let src = dir.join("src");
    let app = src.join("App.mxml");
    write(
        &app,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Metadata><![CDATA[ [Event(name=\"picked\", type=\"Helper\")] ]]></fx:Metadata>\
         </s:Application>",
    );
    let helper = src.join("Helper.as");
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let dirs = std::slice::from_ref(&src);
    let cold = run(Some(&cache), dirs, &[], 1, roots()).expect("cold compiles");
    assert_eq!(cold.parse_stores, 1);
    assert!(
        !cold.units[0].dependencies.iter().any(|d| d == "Helper"),
        "no Helper edge yet"
    );
    let warm = run(Some(&cache), dirs, &[], 1, roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1);
    assert_eq!(warm.gen_hits, 1, "warm generate hit established");
    write(&helper, "package {\npublic class Helper {\n}\n}\n");
    let clean = run(None, dirs, &[], 1, roots()).expect("clean compiles");
    assert!(
        clean.units[0].dependencies.iter().any(|d| d == "Helper"),
        "clean gains the Helper edge"
    );
    let cached = run(Some(&cache), dirs, &[], 1, roots()).expect("cached compiles");
    assert_eq!(cached.parse_hits, 0, "recorded probe drift misses parse");
    assert_eq!(
        cached.gen_hits, 0,
        "recorded generate probe drift misses generate"
    );
    assert_eq!(
        cached.units, clean.units,
        "cached == clean after sibling appears"
    );
    let warm2 = run(Some(&cache), dirs, &[], 1, roots()).expect("warm2 compiles");
    assert_eq!(warm2.parse_hits, 1);
    assert_eq!(warm2.gen_hits, 1);
    assert_eq!(warm2.units, clean.units);
    std::fs::remove_file(&helper).expect("remove Helper");
    let clean_gone = run(None, dirs, &[], 1, roots()).expect("clean without Helper compiles");
    let cached_gone =
        run(Some(&cache), dirs, &[], 1, roots()).expect("cached without Helper compiles");
    assert_eq!(cached_gone.gen_hits, 0, "removal misses generate");
    assert_eq!(cached_gone.units, clean_gone.units);
    assert_eq!(
        cached_gone.units, cold.units,
        "back to the original recordings"
    );
}

#[test]
fn asc_sibling_removal_must_not_hit_analyze() {
    // ASC analyze derives the bare-sibling dep edge through
    // the source-path catalog; removing the sibling after a
    // cached build must miss analyze and error like clean.
    let dir = scratch("asc");
    let src = dir.join("src");
    let main = src.join("Main.as");
    write(
        &main,
        "package {\npublic class Main {\n\
         public function make():Object { var h:Helper = new Helper(); h.extra(); return h; }\n}\n}\n",
    );
    let helper = src.join("Helper.as");
    let helper_v1 = "package {\npublic class Helper {\npublic function extra():void {}\n}\n}\n";
    write(&helper, helper_v1);
    let cache = dir.join("cache");
    let roots = || vec![Source::file(main.clone(), mime::AS)];
    let dirs = std::slice::from_ref(&src);
    let cold = run(Some(&cache), dirs, &[], 1, roots()).expect("cold compiles");
    assert_eq!(cold.units[0].dependencies.clone(), ["Helper"]);
    let warm = run(Some(&cache), dirs, &[], 1, roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1);
    assert_eq!(warm.analyze_hits, 1, "warm analyze hit established");
    assert_eq!(warm.gen_hits, 1);
    std::fs::remove_file(&helper).expect("remove sibling");
    let clean_err = run(None, dirs, &[], 1, roots()).expect_err("clean errors after removal");
    let cached_err =
        run(Some(&cache), dirs, &[], 1, roots()).expect_err("cached must not stale-hit analyze");
    assert_eq!(cached_err, clean_err, "cached error == clean error");
    assert!(
        cached_err.contains("possibly undefined method Helper"),
        "{cached_err}"
    );
    write(&helper, helper_v1);
    let restored = run(Some(&cache), dirs, &[], 1, roots()).expect("restored compiles");
    assert_eq!(restored.units, cold.units, "restored sibling == cold");
    // Content edit of the consulted sibling: the recorded
    // content hash drifts, so analyze misses and the result
    // equals the clean edited compile. The edited sibling no
    // longer declares `extra`, so both compiles error exactly
    // like reference `mxmlc` ("Call to a possibly undefined
    // method extra through a reference with static type
    // Helper."): a stale analyze hit would replay the old
    // success instead.
    write(&helper, "package {\npublic class Helper {\n}\n}\n");
    let clean_edited = run(None, dirs, &[], 1, roots()).expect_err("clean edited errors");
    let cached_edited =
        run(Some(&cache), dirs, &[], 1, roots()).expect_err("cached edited must not stale-hit");
    assert_eq!(
        cached_edited, clean_edited,
        "cached error == clean edited error"
    );
    assert!(
        cached_edited.contains("possibly undefined method extra"),
        "{cached_edited}"
    );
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
    // Pin timestamps (DOS epoch): census framing hashes raw `.swc`
    // bytes; zip's default is wall-clock now (DOS 2s granularity).
    let opts =
        zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    zip.start_file("catalog.xml", opts).expect("catalog");
    zip.write_all(b"<?xml version=\"1.0\" encoding=\"utf-8\"?><swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\"><versions><swc version=\"1.2\" /></versions><libraries><library path=\"library.swf\"><script name=\"widgets/greet\" mod=\"1\" signatureChecksum=\"2\"><def id=\"widgets:greet\" /></script></library></libraries></swc>").expect("catalog bytes");
    zip.start_file("library.swf", opts).expect("library");
    zip.write_all(&wrap_abc_in_swf(&abc))
        .expect("library bytes");
    zip.finish().expect("finish swc");
}

#[test]
fn asc_package_function_swc_swap_misses_parse() {
    // audit: parse1's package-function filter consults
    // SWC ABC script traits behind the census name. The parse
    // key now frames `.swc` census origins (slice 11) so the
    // swap misses parse directly; analyze re-derivation and
    // `resolveExpression` promotion then converge deps to the
    // clean compile (both forms carry the edge clean).
    let dir = scratch("pkgfn");
    let src = dir.join("src");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::create_dir_all(&lib).expect("lib");
    let main = src.join("Main.as");
    write(
        &main,
        "package {\nimport widgets.greet;\npublic class Main {\n\
         public function run():Object { var x:Object = greet; return x; }\n}\n}\n",
    );
    let swc = lib.join("widgets.swc");
    let seed = vec![("widgets.greet", swc.to_string_lossy().into_owned())];
    let cache = dir.join("cache");
    let roots = || vec![Source::file(main.clone(), mime::AS)];
    let dirs = std::slice::from_ref(&src);
    let as_class =
        "package widgets {\npublic class greet {\npublic function greet():void {}\n}\n}\n";
    let as_function = "package widgets {\npublic function greet():String { return \"hi\"; }\n}\n";
    build_widgets_swc(&swc, as_class);
    let cold = run(Some(&cache), dirs, &seed, 1, roots()).expect("cold (class) compiles");
    assert_eq!(cold.parse_stores, 1);
    assert!(
        cold.units[0]
            .dependencies
            .iter()
            .any(|d| d == "widgets.greet"),
        "class form records the dep edge: {:?}",
        cold.units[0].dependencies.clone()
    );
    let warm = run(Some(&cache), dirs, &seed, 1, roots()).expect("warm (class) compiles");
    assert_eq!(warm.parse_hits, 1);
    assert_eq!(warm.units, cold.units);
    // Swap to the package-function form (identical catalog).
    // Clean still carries the edge via resolve promotion;
    // the cached build must converge to it exactly.
    build_widgets_swc(&swc, as_function);
    let clean = run(None, dirs, &seed, 1, roots()).expect("clean (function) compiles");
    assert!(
        clean.units[0]
            .dependencies
            .iter()
            .any(|d| d == "widgets.greet"),
        "promotion dominates clean too: {:?}",
        clean.units[0].dependencies.clone()
    );
    let cached = run(Some(&cache), dirs, &seed, 1, roots()).expect("cached (function) compiles");
    assert_eq!(
        cached.parse_hits, 0,
        "SWC hint swap misses parse (.swc framing)"
    );
    assert_eq!(
        cached.analyze_hits, 0,
        "analyze .swc framing misses and re-derives"
    );
    assert_eq!(cached.units, clean.units, "cached == clean after SWC swap");
    // And back: the reverse swap converges to the cold form.
    build_widgets_swc(&swc, as_class);
    let cached_back =
        run(Some(&cache), dirs, &seed, 1, roots()).expect("cached back (class) compiles");
    assert_eq!(
        cached_back.parse_hits, 1,
        "reverse swap hits the class-form parse entry"
    );
    assert_eq!(
        cached_back.analyze_hits, 1,
        "reverse swap hits the class-form entry again"
    );
    assert_eq!(
        cached_back.units, cold.units,
        "cached back == cold class form"
    );
}

#[test]
fn jobs4_warm_cache_hits_and_matches_cold() {
    // Merge-union guard: cache-on batch2 restricts to serial
    // `run_stage`; warm jobs=4 hits and matches the cold units.
    let dir = scratch("jobs");
    let src = dir.join("src");
    let app = src.join("App.mxml");
    write(
        &app,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Metadata><![CDATA[ [Event(name=\"picked\", type=\"Helper\")] ]]></fx:Metadata>\
         </s:Application>",
    );
    write(
        &src.join("Helper.as"),
        "package {\npublic class Helper {\n}\n}\n",
    );
    let main = src.join("Main.as");
    write(
        &main,
        "package {\npublic class Main {\n\
         public function make():Object { return new Helper(); }\n}\n}\n",
    );
    let cache = dir.join("cache");
    let roots = || {
        vec![
            Source::file(app.clone(), mime::MXML),
            Source::file(main.clone(), mime::AS),
        ]
    };
    let dirs = std::slice::from_ref(&src);
    let cold = run(Some(&cache), dirs, &[], 4, roots()).expect("cold compiles");
    assert_eq!(cold.parse_stores, 2, "both units stored parse entries");
    // Pre-existing (verified at 2916e512): the ASC unit's
    // generate key changes cold->warm in multi-unit compiles
    // (one extra miss, then steady-state hits); outputs equal.
    let warm_jobs = run(Some(&cache), dirs, &[], 4, roots()).expect("warm jobs=4 compiles");
    assert_eq!(
        warm_jobs.parse_hits, 2,
        "jobs=4 warm hits parse (restricted serial path)"
    );
    assert!(
        warm_jobs.gen_hits >= 1,
        "jobs=4 warm hits generate (steady state)"
    );
    assert_eq!(warm_jobs.units, cold.units, "jobs=4 warm == cold");
    let clean_jobs = run(None, dirs, &[], 4, roots()).expect("clean jobs=4 compiles");
    assert_eq!(clean_jobs.units, cold.units, "jobs=4 clean == cold cached");
}
