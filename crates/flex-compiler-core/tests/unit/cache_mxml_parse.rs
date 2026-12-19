//! Slice-8 MXML parsed-entry regressions: warm==cold==clean with seeding
//! replay; sibling/SWC/census-origin mutations miss; corrupt heals.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flex_compiler_core::{
    AscAdapter, CompilationUnit, CompileConfig, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    NullBenchmark, Source, SourcePath, SubCompiler, SwcAdapter, SymbolTable, mime,
};

#[derive(Debug, PartialEq)]
struct Projection {
    bytes: Vec<u8>,
    definitions: Vec<String>,
    dependencies: Vec<String>,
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
            let mut ancestors: Vec<&str> = info.ancestors.iter().map(String::as_str).collect();
            ancestors.sort_unstable();
            format!(
                "{qname}|{}|{:?}|{:?}|{}",
                props.join(","),
                info.default_property,
                info.frame_factory_class,
                ancestors.join(",")
            )
        })
        .collect();
    views.sort();
    Projection {
        bytes: unit.generated.bytes().expect("bytes").to_vec(),
        definitions: unit.defs.definitions().map(|q| q.to_string()).collect(),
        dependencies: unit.deps.names().map(|q| q.to_string()).collect(),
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
    definitions: HashMap<flex_ids::QName, flex_ids::Symbol>,
}

/// One Driver compile with fresh adapters (CLI shape): MXML
/// adapter + cache probe share the same source directories.
fn run(
    cache: Option<&Path>,
    dirs: &[PathBuf],
    seed: &[(String, String)],
    roots: Vec<Source>,
) -> Result<Outcome, String> {
    let dir_strings: Vec<String> = dirs
        .iter()
        .map(|dir| dir.to_string_lossy().into_owned())
        .collect();
    let asc = AscAdapter::new();
    let mxml =
        MxmlAdapter::with_source_path(SourcePath::from_directories(dir_strings.clone(), false));
    let (swc, css) = (SwcAdapter::new(), CssAdapter::new());
    let config = CompileConfig {
        incremental_cache_dir: cache.map(Path::to_path_buf),
        incremental_source_path: dirs.iter().map(PathBuf::from).collect(),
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
                definitions: symbols.definitions().clone(),
            })
        }
        Err(err) => Err(format!("{err}")),
    }
}
fn scratch(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-mxml-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}
const APP_HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
xmlns:s=\"library://ns.adobe.com/flex/spark\"";

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write fixture");
}
#[test]
fn seeding_replay_and_sibling_mutations() {
    // Blocker 2: script-import seeding replays from the delta;
    // sibling removal/edit changes the tree census and misses.
    let dir = scratch("seed");
    let src = dir.join("src");
    std::fs::create_dir_all(src.join("sibling")).expect("src tree");
    let widget = src.join("sibling/Widget.as");
    let widget_v1 = "package sibling {\npublic class Widget {\npublic var label:String;\n}\n}\n";
    write(&widget, widget_v1);
    let app = src.join("App.mxml");
    write(
        &app,
        &format!(
            "{APP_HEAD} xmlns:w=\"sibling.*\">\
             <fx:Script><![CDATA[ import sibling.Widget; ]]></fx:Script>\
             <w:Widget id=\"w\" label=\"hi\"/></s:Application>"
        ),
    );
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    let cold = run(Some(&cache), std::slice::from_ref(&src), &[], roots()).expect("cold compiles");
    assert_eq!(cold.parse_stores, 1, "cold stores the parsed entry");
    let widget_qname = flex_ids::QName::parse_any("sibling.Widget");
    let seed_origin = cold
        .definitions
        .get(&widget_qname)
        .expect("parse1 seeded import");
    assert!(seed_origin.ends_with("sibling/Widget.as"), "{seed_origin}");
    let clean = run(None, std::slice::from_ref(&src), &[], roots()).expect("clean compiles");
    assert_eq!(clean.units, cold.units, "cold == clean");
    let warm = run(Some(&cache), std::slice::from_ref(&src), &[], roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1, "warm skips parse1+parse2 cross-run");
    assert_eq!(warm.units, cold.units, "warm == cold (views replayed)");
    assert_eq!(
        warm.definitions.get(&widget_qname),
        cold.definitions.get(&widget_qname)
    );
    std::fs::remove_file(&widget).expect("remove sibling");
    let cached_err = run(Some(&cache), std::slice::from_ref(&src), &[], roots())
        .expect_err("removed sibling must not stale-hit");
    let clean_err =
        run(None, std::slice::from_ref(&src), &[], roots()).expect_err("clean errors too");
    assert_eq!(cached_err, clean_err, "cached error == clean error");
    assert!(cached_err.contains("Could not resolve"), "{cached_err}");
    write(&widget, widget_v1);
    let restored =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots()).expect("restored compiles");
    assert_eq!(restored.units, cold.units, "restored sibling == cold");
    write(&widget, "package sibling {\npublic class Widget {\n}\n}\n");
    // Removing the set property errors live at parse1; a stale hit
    // would succeed instead. Cached must error identically to clean.
    let clean_err =
        run(None, std::slice::from_ref(&src), &[], roots()).expect_err("clean edited errors");
    assert!(
        clean_err.contains("Cannot resolve attribute 'label'"),
        "fixture sensitivity: {clean_err}"
    );
    let cached_err = run(Some(&cache), std::slice::from_ref(&src), &[], roots())
        .expect_err("cached edited errors (miss)");
    assert_eq!(
        cached_err, clean_err,
        "cached edited error == clean edited error"
    );
}

/// Minimal uncompressed SWF with one DoABC2 tag (AscAdapter emits raw ABC).
fn wrap_abc_in_swf(abc: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.push(0); // RECT: nbits = 0, all bounds zero
    body.extend_from_slice(&[0, 24]); // frame rate 24.0 (8.8 fixed)
    body.extend_from_slice(&1u16.to_le_bytes()); // frame count
    let mut payload = Vec::new();
    payload.extend_from_slice(&0u32.to_le_bytes()); // DoABC2 flags
    payload.extend_from_slice(b"widgets/Gadget\0");
    payload.extend_from_slice(abc);
    body.extend_from_slice(&((82u16 << 6) | 63).to_le_bytes()); // DoABC2, long form
    body.extend_from_slice(&u32::try_from(payload.len()).expect("tiny").to_le_bytes());
    body.extend_from_slice(&payload);
    body.extend_from_slice(&0u16.to_le_bytes()); // End tag
    let mut swf = Vec::new();
    swf.extend_from_slice(b"FWS");
    swf.push(9);
    swf.extend_from_slice(&u32::try_from(8 + body.len()).expect("tiny").to_le_bytes());
    swf.extend_from_slice(&body);
    swf
}
fn build_gadget_swc(path: &Path, class_src: &str) {
    let asc = AscAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let link = driver
        .compile(
            vec![Source::inline("Gadget.as", mime::AS, class_src)],
            &mut symbols,
            &mut pre,
        )
        .expect("compile gadget class");
    let unit = &link.units[0];
    let abc = unit.generated.bytes().expect("gadget abc bytes").to_vec();
    let swf = wrap_abc_in_swf(&abc);
    let file = std::fs::File::create(path).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    // Pin timestamps (DOS epoch; same latent nondeterminism as
    // cache_gen_probes::build_widgets_swc): raw-byte census framing.
    let opts =
        zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    zip.start_file("catalog.xml", opts).expect("catalog");
    let catalog = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
        "<swc xmlns=\"http://www.adobe.com/flash/swccatalog/9\">",
        "<versions><swc version=\"1.2\" /></versions>",
        "<libraries><library path=\"library.swf\">",
        "<script name=\"widgets/Gadget\" mod=\"1\" signatureChecksum=\"2\">",
        "<def id=\"widgets:Gadget\" /></script></library></libraries></swc>"
    );
    zip.write_all(catalog.as_bytes()).expect("catalog bytes");
    zip.start_file("library.swf", opts).expect("library");
    zip.write_all(&swf).expect("library bytes");
    zip.finish().expect("finish swc");
}
#[test]
fn swc_member_table_swap_misses() {
    // Blocker 1: same catalog, same census origin string, ABC
    // member tables differ — only census-origin framing misses.
    let dir = scratch("swc");
    let src = dir.join("src");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::create_dir_all(&lib).expect("lib");
    let swc = lib.join("gadget.swc");
    let app = src.join("App.mxml");
    write(
        &app,
        &format!(
            "{APP_HEAD}>\
             <fx:Script><![CDATA[ import widgets.Gadget; private var g:Gadget; ]]></fx:Script>\
             </s:Application>"
        ),
    );
    let seed = vec![(
        "widgets.Gadget".to_string(),
        swc.to_string_lossy().into_owned(),
    )];
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];
    build_gadget_swc(
        &swc,
        "package widgets {\npublic class Gadget {\npublic var label:String;\n}\n}\n",
    );
    let cold =
        run(Some(&cache), std::slice::from_ref(&src), &seed, roots()).expect("cold v1 compiles");
    assert_eq!(cold.parse_stores, 1);
    let warm =
        run(Some(&cache), std::slice::from_ref(&src), &seed, roots()).expect("warm v1 compiles");
    assert_eq!(warm.parse_hits, 1, "warm v1 hits");
    assert_eq!(warm.units, cold.units, "warm v1 == cold v1");

    build_gadget_swc(
        &swc,
        "package widgets {\npublic class Gadget {\npublic var label:String;\n\
         public var extra:String;\n}\n}\n",
    );
    let clean_v2 =
        run(None, std::slice::from_ref(&src), &seed, roots()).expect("clean v2 compiles");
    assert_ne!(
        clean_v2.units[0].views, cold.units[0].views,
        "fixture sensitivity: member-table change alters the view"
    );
    let cached_v2 =
        run(Some(&cache), std::slice::from_ref(&src), &seed, roots()).expect("cached v2 compiles");
    assert_eq!(
        cached_v2.parse_hits, 0,
        "SWC payload swap misses (blocker 1 framing)"
    );
    assert_eq!(cached_v2.units, clean_v2.units, "cached v2 == clean v2");
}
#[test]
fn census_origin_edit_outside_tree_misses() {
    // Blocker 3 + harvest folds: census-origin `.as` outside the
    // probe tree with `[Frame]`; tree unchanged, only framing misses.
    let dir = scratch("frame");
    let src = dir.join("src");
    let ext = dir.join("ext");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::create_dir_all(&ext).expect("ext");
    let root_as = ext.join("Application.as");
    let root_v1 = "package roots {\n[Frame(factoryClass=\"roots.RootFactory\")]\n\
public class Application {\n}\n}\n";
    write(&root_as, root_v1);
    // Tree copy: probe existence only; census (ext copy) folds/scrapes.
    std::fs::create_dir_all(src.join("roots")).expect("roots dir");
    write(&src.join("roots/Application.as"), root_v1);
    let app = src.join("App.mxml");
    write(
        &app,
        "<roots:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:roots=\"roots.*\"></roots:Application>",
    );
    let seed = vec![(
        "roots.Application".to_string(),
        root_as.to_string_lossy().into_owned(),
    )];
    let cache = dir.join("cache");
    let roots = || vec![Source::file(app.clone(), mime::MXML)];

    let cold =
        run(Some(&cache), std::slice::from_ref(&src), &seed, roots()).expect("cold compiles");
    assert!(
        cold.units[0]
            .context
            .iter()
            .any(|(k, v)| k == "mxml.frame_factory" && v == "roots.RootFactory"),
        "frame factory harvested: {:?}",
        cold.units[0].context
    );
    let warm =
        run(Some(&cache), std::slice::from_ref(&src), &seed, roots()).expect("warm compiles");
    assert_eq!(warm.parse_hits, 1, "warm hits");
    assert_eq!(warm.units, cold.units);

    write(
        &root_as,
        "package roots {\n[Frame(factoryClass=\"roots.OtherFactory\")]\n\
public class Application {\n}\n}\n",
    );
    let clean =
        run(None, std::slice::from_ref(&src), &seed, roots()).expect("clean edited compiles");
    assert_ne!(
        clean.units, cold.units,
        "fixture sensitivity: factory change is visible"
    );
    let cached = run(Some(&cache), std::slice::from_ref(&src), &seed, roots())
        .expect("cached edited compiles");
    assert_eq!(cached.parse_hits, 0, "census-origin edit misses");
    assert_eq!(cached.units, clean.units, "cached edited == clean edited");
}
#[test]
fn corrupt_parsed_entry_heals_and_timing_note() {
    let dir = scratch("heal");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    let mut roots = Vec::new();
    for index in 0..8 {
        let app = src.join(format!("App{index}.mxml"));
        write(&app, &format!("{APP_HEAD}></s:Application>"));
        roots.push(Source::file(app, mime::MXML));
    }
    let cache = dir.join("cache");
    let cold =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots.clone()).expect("cold compiles");
    let started = std::time::Instant::now();
    let warm =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots.clone()).expect("warm compiles");
    let warm_elapsed = started.elapsed();
    assert_eq!(warm.parse_hits, 8, "all parse entries hit warm");
    assert_eq!(warm.units, cold.units, "warm == cold at scale");
    eprintln!("mxml parse timing (printed, not asserted): warm 8 units = {warm_elapsed:?}");

    // Corrupt every parsed entry: decode-fail must fall back to a
    // live parse and re-store (heal), outputs unchanged.
    let parsed_dir = cache.join("parsed");
    for entry in std::fs::read_dir(&parsed_dir)
        .expect("parsed dir")
        .flatten()
    {
        std::fs::write(entry.path(), b"garbage").expect("corrupt entry");
    }
    let healed =
        run(Some(&cache), std::slice::from_ref(&src), &[], roots).expect("healed compiles");
    assert_eq!(healed.parse_hits, 0, "corrupt entries miss");
    assert_eq!(healed.parse_stores, 8, "corrupt entries re-store");
    assert_eq!(healed.units, cold.units, "healed == cold");
}
