//! in-compile parse-memo regressions: memo on/off
//! projections identical per admitted adapter; parse counts
//! drop deterministically (asserted); no stale hits after
//! within-compile source changes (include edits).

use flex_as3::adapters::{AscAdapter, MxmlAdapter};
use flex_driver::{Driver, I18nAdapter, NullBenchmark};
use flex_resolve::{
    CompilationUnit, CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    generated_text: Option<String>,
    definitions: Vec<String>,
    dependencies: Vec<String>,
    diagnostics: Vec<String>,
    context: Vec<(String, String)>,
}

fn project(unit: &CompilationUnit) -> Projection {
    let mut context: Vec<(String, String)> = unit
        .context
        .attributes
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    context.sort();
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        generated_text: unit.generated.text().map(str::to_string),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
        context,
    }
}

fn compile_asc(adapter: &AscAdapter, roots: Vec<Source>) -> Result<Vec<Projection>, String> {
    compile_asc_factor(adapter, roots, 1000)
}

fn compile_asc_factor(
    adapter: &AscAdapter,
    roots: Vec<Source>,
    factor: u32,
) -> Result<Vec<Projection>, String> {
    let config = CompileConfig {
        factor,
        ..CompileConfig::default()
    };
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(config, vec![adapter as &dyn SubCompiler], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(link) => Ok(link.units.iter().map(project).collect()),
        Err(err) => Err(format!("{err}")),
    }
}

const MAIN_AS: &str = "package {\nimport util.Helper;\npublic class Main {\n\
public function run():String { return new Helper().greet(); }\n}\n}\n";
const HELPER_AS: &str = "package util {\npublic class Helper {\n\
public function greet():String { return \"hi\"; }\n}\n}\n";

fn asc_pair() -> Vec<Source> {
    vec![
        Source::inline("Main.as", mime::AS, MAIN_AS),
        Source::inline("Helper.as", mime::AS, HELPER_AS),
    ]
}

#[test]
fn asc_memo_counts_and_identity() {
    // 8 parse sites per unit (preprocess, parse1, parse2,
    // analyze1-4, generate) collapse to 1 parse per unit.
    let adapter = AscAdapter::new();
    let on = compile_asc(&adapter, asc_pair()).expect("memo-on compiles");
    let (hits, misses) = adapter.parse_memo_stats();
    assert_eq!(misses, 2, "one parse per distinct source text");
    assert_eq!(hits, 14, "remaining 7 sites per unit hit the memo");

    let mut off_adapter = AscAdapter::new();
    off_adapter.parse_memo_enabled = false;
    let off = compile_asc(&off_adapter, asc_pair()).expect("memo-off compiles");
    assert_eq!(
        off_adapter.parse_memo_stats(),
        (0, 0),
        "memo never consulted"
    );
    assert_eq!(on, off, "memo on/off projections identical");

    // Error identity: a broken source renders identically.
    let broken = |adapter: &AscAdapter| {
        compile_asc(
            adapter,
            vec![Source::inline(
                "Bad.as",
                mime::AS,
                "package { public class Bad {\n",
            )],
        )
    };
    let on_err = broken(&AscAdapter::new()).expect_err("broken source errors");
    let off_err = broken(&off_adapter).expect_err("broken source errors (off)");
    assert_eq!(on_err, off_err, "diagnostics identical with memo on/off");
}

#[test]
fn asc_include_edit_never_stale_hits() {
    // Same adapter reused across compiles: editing an included
    // file changes the expanded-text key, so the next compile
    // re-parses and reflects the edit (no stale memo hit).
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-memo-inc-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let main = dir.join("Main.as");
    let frag = dir.join("frag.as");
    std::fs::write(
        &main,
        "package {\npublic class Main {\ninclude \"frag.as\";\n}\n}\n",
    )
    .expect("write main");
    let write_frag = |body: &str| {
        std::fs::write(
            &frag,
            format!("public function greet():String {{ return \"{body}\"; }}\n"),
        )
        .expect("write frag");
    };
    write_frag("v1");
    let adapter = AscAdapter::new();
    let run = |factor: u32| {
        compile_asc_factor(&adapter, vec![Source::file(main.clone(), mime::AS)], factor)
            .expect("compile")
    };
    let v1 = run(1000);
    assert!(contains(&v1[0].bytes, "v1"));
    assert_eq!(adapter.parse_memo_stats().1, 1, "one miss for the v1 text");

    write_frag("v2");
    let v2 = run(1000);
    assert!(contains(&v2[0].bytes, "v2"), "include edit reaches ABC");
    assert_eq!(
        adapter.parse_memo_stats().1,
        2,
        "edited text re-parses (miss)"
    );

    // Tiny budget factor (eviction pressure): still correct,
    // and unchanged text hits the memo again.
    let v2_again = run(1);
    assert_eq!(v2_again, v2, "factor=1 projections identical");
    assert_eq!(
        adapter.parse_memo_stats().1,
        2,
        "no new miss on unchanged text"
    );
}

fn contains(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn mxml_memo_reuse_across_parse_stages() {
    let adapter = MxmlAdapter::new();
    let source = Source::inline(
        "App.mxml",
        mime::MXML,
        "<?xml version=\"1.0\"?><fx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\"></fx:Application>",
    );
    let mut symbols = SymbolTable::default();
    let mut first = CompilationUnit::for_source(&source);
    adapter
        .parse1(&source, &mut first, &mut symbols)
        .expect("parse1");
    adapter.parse2(&source, &mut first).expect("parse2");
    let mut second = CompilationUnit::for_source(&source);
    adapter
        .parse1(&source, &mut second, &mut symbols)
        .expect("parse1 again");
    adapter.parse2(&source, &mut second).expect("parse2 again");
    assert_eq!(adapter.parse_memo_stats(), (3, 1), "1 miss + 3 hits");
    assert_eq!(first.defs.list, second.defs.list);
    assert_eq!(first.diags, second.diags);
    let ctx = |u: &CompilationUnit| {
        let mut attrs: Vec<(String, String)> = u
            .context
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        attrs.sort();
        attrs
    };
    assert_eq!(
        ctx(&first),
        ctx(&second),
        "context identical from shared tree"
    );
}

#[test]
fn i18n_parse_cache_hit_and_embed_probe_miss() {
    // Slice 7: i18n parse1 admits cross-run persistence; the
    // Embed existence probe is content-framed, so deleting the
    // embed file misses the parse entry and re-errors live.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-i18n-cache-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let props = dir.join("core.properties");
    let img = dir.join("img.png");
    std::fs::write(&props, "greeting=Hello\npic=Embed(source=\"img.png\")\n").expect("props");
    std::fs::write(&img, b"PNGDATA").expect("img");
    let cache = dir.join("cache");
    let run = |cache: Option<&std::path::Path>| {
        let adapter = I18nAdapter::new();
        let config = CompileConfig {
            incremental_cache_dir: cache.map(std::path::Path::to_path_buf),
            ..CompileConfig::default()
        };
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(config, vec![&adapter as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let roots = vec![Source::file(props.clone(), mime::PROPERTIES)];
        match driver.compile(roots, &mut symbols, &mut pre) {
            Ok(link) => {
                let unit = &link.units[0];
                Ok((
                    unit.generated.bytes().expect("bytes").to_vec(),
                    unit.defs
                        .definitions()
                        .map(|q| q.to_string())
                        .collect::<Vec<String>>(),
                    unit.diags.clone(),
                    driver.cache_stats(),
                ))
            }
            Err(err) => Err(format!("{err}")),
        }
    };

    let (cold_bytes, cold_defs, _, cold_stats) = run(Some(&cache)).expect("cold compiles");
    assert_eq!(cold_stats.expect("cache on").parse_stores, 1);
    assert_eq!(cold_defs, vec!["en_US$core_properties".to_string()]);
    let (warm_bytes, warm_defs, _, warm_stats) = run(Some(&cache)).expect("warm compiles");
    assert_eq!(warm_bytes, cold_bytes, "warm bytes == cold");
    assert_eq!(warm_defs, cold_defs);
    assert_eq!(
        warm_stats.expect("cache on").parse_hits,
        1,
        "parse1 skipped warm"
    );

    std::fs::remove_file(&img).expect("delete embed file");
    let cached_err = run(Some(&cache)).expect_err("missing embed must error, not stale-hit");
    assert!(cached_err.contains("Invalid Embed"), "{cached_err}");
    let clean_err = run(None).expect_err("clean compile errors identically");
    assert_eq!(cached_err, clean_err, "cached error == clean error");

    std::fs::write(&img, b"PNGDATA").expect("restore embed file");
    let (restored_bytes, _, _, _) = run(Some(&cache)).expect("restored file compiles");
    assert_eq!(restored_bytes, cold_bytes, "restored == cold");
}

#[test]
fn i18n_memo_reuse_across_parse_stages() {
    let adapter = I18nAdapter::new();
    let source = Source::inline(
        "core.properties",
        mime::PROPERTIES,
        "greeting=Hello\nfarewell=Bye\n",
    );
    let mut symbols = SymbolTable::default();
    let mut run_one = |adapter: &I18nAdapter| {
        let mut unit = CompilationUnit::for_source(&source);
        adapter
            .parse1(&source, &mut unit, &mut symbols)
            .expect("parse1");
        adapter
            .analyze(&source, 1, &mut unit, &mut symbols)
            .expect("analyze1");
        adapter
            .generate(&source, &mut unit, &mut symbols)
            .expect("generate");
        unit.generated.bytes().expect("bytes").to_vec()
    };
    let first = run_one(&adapter);
    let second = run_one(&adapter);
    assert_eq!(first, second, "memo-hit bytes identical");
    // Per unit: parse1+analyze1+generate = 3 sites; first unit
    // misses once and hits twice, second unit hits thrice.
    assert_eq!(adapter.parse_memo_stats(), (5, 1));
}
