//! recorded-probe regressions: unrelated tree changes
//! keep parse hits; consulted-candidate changes miss; old-format
//! (pre-serde) entries heal. proofs live in
//! `cache_mxml_parse.rs` and must keep passing.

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
    context: Vec<(String, String)>,
    views: Vec<String>,
}

fn project(unit: &CompilationUnit) -> Projection {
    let mut context: Vec<(String, String)> = unit
        .context
        .attributes
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    context.sort();
    let mut views: Vec<String> = unit
        .mxml_components
        .iter()
        .map(|(qname, info)| {
            let mut props: Vec<&str> = info.properties.keys().map(String::as_str).collect();
            props.sort_unstable();
            format!("{qname}|{}", props.join(","))
        })
        .collect();
    views.sort();
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        diagnostics: unit.diags.texts().map(ToString::to_string).collect(),
        context,
        views,
    }
}

#[derive(Debug)]
struct Outcome {
    units: Vec<Projection>,
    parse_hits: u64,
    parse_stores: u64,
    definitions: HashMap<ash_ids::QName, ash_ids::Symbol>,
}

fn run(cache: Option<&Path>, dirs: &[PathBuf], roots: Vec<Source>) -> Result<Outcome, String> {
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
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(link) => {
            let stats = driver.cache_stats();
            Ok(Outcome {
                units: link.units.iter().map(project).collect(),
                parse_hits: stats.map_or(0, |s| s.parse_hits),
                parse_stores: stats.map_or(0, |s| s.parse_stores),
                definitions: symbols.definitions().clone(),
            })
        }
        Err(err) => Err(format!("{err}")),
    }
}

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("flex-mxml-probes-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("fixture dir");
    }
    std::fs::write(path, text).expect("write fixture");
}

const APP: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:w=\"sibling.*\">\
<fx:Script><![CDATA[ import sibling.Widget; ]]></fx:Script>\
<w:Widget id=\"w\" label=\"hi\"/></s:Application>";

const WIDGET: &str = "package sibling {\npublic class Widget {\npublic var label:String;\n}\n}\n";

fn widget_project(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(tag);
    let src = dir.join("src");
    let widget = src.join("sibling/Widget.as");
    write(&widget, WIDGET);
    let app = src.join("App.mxml");
    write(&app, APP);
    (dir, src, widget)
}

#[test]
fn unrelated_tree_changes_keep_parse_hit() {
    let (dir, src, _widget) = widget_project("unrelated");
    let unrelated = src.join("other/Unrelated.as");
    write(
        &unrelated,
        "package other {\npublic class Unrelated {\npublic var x:String;\n}\n}\n",
    );
    let app = src.join("App.mxml");
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let cold = run(Some(&cache), std::slice::from_ref(&src), roots()).expect("cold compiles");
    assert_eq!(cold.parse_stores, 1);
    let warm = run(Some(&cache), std::slice::from_ref(&src), roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1, "warm hit established");

    // Edit a file no probe touched: 's tree census
    // missed here; recorded probes must retain the hit.
    write(
        &unrelated,
        "package other {\npublic class Unrelated {\npublic var x:String;\npublic var y:String;\n}\n}\n",
    );
    let after_edit =
        run(Some(&cache), std::slice::from_ref(&src), roots()).expect("edited unrelated compiles");
    assert_eq!(
        after_edit.parse_hits, 1,
        "unrelated edit keeps the parse hit"
    );
    assert_eq!(
        after_edit.units, cold.units,
        "output unchanged and clean-identical"
    );

    // Add a new file elsewhere in the tree: still unprobed.
    write(
        &src.join("other/Added.as"),
        "package other {\npublic class Added {\n}\n}\n",
    );
    let after_add =
        run(Some(&cache), std::slice::from_ref(&src), roots()).expect("added file compiles");
    assert_eq!(
        after_add.parse_hits, 1,
        "unrelated addition keeps the parse hit"
    );
    assert_eq!(after_add.units, cold.units);
    let clean = run(None, std::slice::from_ref(&src), roots()).expect("clean compiles");
    assert_eq!(clean.units, cold.units, "clean agrees throughout");
}

#[test]
fn consulted_candidate_changes_miss() {
    let dir = scratch("consulted");
    let src_a = dir.join("srcA");
    let src_b = dir.join("srcB");
    let widget = src_b.join("sibling/Widget.as");
    write(&widget, WIDGET);
    let app = src_b.join("App.mxml");
    write(&app, APP);
    let dirs = vec![src_a.clone(), src_b.clone()];
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let cold = run(Some(&cache), &dirs, roots()).expect("cold compiles");
    let origin = cold
        .definitions
        .get(&ash_ids::QName::parse_any("sibling.Widget"))
        .expect("seeded");
    assert!(origin.contains("srcB"), "seeded from srcB: {origin}");
    assert_eq!(
        run(Some(&cache), &dirs, roots()).expect("warm").parse_hits,
        1
    );

    // Consulted candidate edited (content drift): miss + clean-equal.
    write(
        &widget,
        "package sibling {\npublic class Widget {\npublic var label:String;\npublic var extra:String;\n}\n}\n",
    );
    let clean_edited = run(None, &dirs, roots()).expect("clean edited compiles");
    assert_ne!(
        clean_edited.units[0].views, cold.units[0].views,
        "sensitivity: views change"
    );
    let cached_edited = run(Some(&cache), &dirs, roots()).expect("cached edited compiles");
    assert_eq!(cached_edited.parse_hits, 0, "consulted edit misses");
    assert_eq!(cached_edited.units, clean_edited.units);

    // Restoring the file misses again (stored hash is the edited one).
    write(&widget, WIDGET);
    let restored = run(Some(&cache), &dirs, roots()).expect("restored compiles");
    assert_eq!(
        restored.parse_hits, 0,
        "restore misses against edited entry"
    );
    assert_eq!(restored.units, cold.units);

    // Same candidate added earlier in the probe chain: the
    // recorded resolved path changes, so verification misses
    // even though the content is identical.
    let earlier = src_a.join("sibling/Widget.as");
    write(&earlier, WIDGET);
    let clean_earlier = run(None, &dirs, roots()).expect("clean earlier compiles");
    let cached_earlier = run(Some(&cache), &dirs, roots()).expect("cached earlier compiles");
    assert_eq!(
        cached_earlier.parse_hits, 0,
        "earlier-chain addition misses"
    );
    assert_eq!(cached_earlier.units, clean_earlier.units);
    assert_eq!(
        cached_earlier.units, cold.units,
        "same content, same output"
    );
}

#[test]
fn old_format_entry_heals() {
    let dir = scratch("heal");
    let src = dir.join("src");
    let app = src.join("App.mxml");
    write(
        &app,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\"></s:Application>",
    );
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let cold = run(Some(&cache), std::slice::from_ref(&src), roots()).expect("cold compiles");
    assert_eq!(cold.parse_stores, 1);
    assert_eq!(
        run(Some(&cache), std::slice::from_ref(&src), roots())
            .expect("warm")
            .parse_hits,
        1
    );

    // Rewrite the stored entry with the pre-serde header (old
    // magic + v4): decode must miss (never error), re-parse
    // live, and re-store in the current format.
    let parsed: Vec<PathBuf> = std::fs::read_dir(cache.join("parsed"))
        .expect("parsed dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "bin"))
        .collect();
    assert_eq!(parsed.len(), 1, "one parsed entry");
    let mut bytes = std::fs::read(&parsed[0]).expect("read entry");
    assert_eq!(&bytes[..8], b"FLXPAR01", "stored with the serde magic");
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        7,
        "stored as format v7"
    );
    bytes[..8].copy_from_slice(b"FLXPARSE");
    bytes[8..12].copy_from_slice(&4u32.to_le_bytes());
    std::fs::write(&parsed[0], &bytes).expect("downgrade entry");

    let healed = run(Some(&cache), std::slice::from_ref(&src), roots()).expect("healed compiles");
    assert_eq!(healed.parse_hits, 0, "old-format entry misses");
    assert_eq!(healed.parse_stores, 1, "old-format entry re-stored");
    assert_eq!(healed.units, cold.units, "healed == cold");
    let bytes = std::fs::read(&parsed[0]).expect("read healed entry");
    assert_eq!(&bytes[..8], b"FLXPAR01", "healed entry has the serde magic");
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        7,
        "healed entry is format v7"
    );
    assert_eq!(
        run(Some(&cache), std::slice::from_ref(&src), roots())
            .expect("warm again")
            .parse_hits,
        1
    );
}
