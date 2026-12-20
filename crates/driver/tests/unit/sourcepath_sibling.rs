//! Same-package sibling `.as` resolution through `SourcePath`
//! (AdvancedStyleClientTests shape, public API only).
//!
//! Java `CompilerAPI.findDefinition` (`:3230-3268`) searches the source
//! list/source path before the SWC context, so a sibling file in a
//! framework-prefixed package (`spark.views.styleTest.ADVStyleTestEvent`)
//! resolves and is pulled as its own compilation unit.

use flex_as3::adapters::{AscAdapter, MxmlAdapter};
use flex_driver::{Driver, LinkInput, NullBenchmark};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{
    CompilationUnit, CompileConfig, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-sourcepath-sibling-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn compile(dir: &std::path::Path, root: &std::path::Path) -> Result<LinkInput, String> {
    compile_debug(dir, root, false)
}

fn compile_debug(
    dir: &std::path::Path,
    root: &std::path::Path,
    debug: bool,
) -> Result<LinkInput, String> {
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let mut asc = AscAdapter::new().with_source_path(source_path.clone());
    asc.debug = debug;
    let mut bench = NullBenchmark;
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(source_path);
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    driver
        .compile(vec![Source::file(root, mime::AS)], &mut symbols, &mut pre)
        .map_err(|e| e.to_string())
}

#[test]
fn framework_prefix_same_package_sibling_compiles() {
    let dir = scratch("spark");
    let pkg_dir = dir.join("spark/views/sample");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(
        pkg_dir.join("SiblingEvent.as"),
        "package spark.views.sample {\npublic class SiblingEvent { public function SiblingEvent() {} }\n}\n",
    )
    .unwrap();
    let main = pkg_dir.join("SiblingClient.as");
    std::fs::write(
        &main,
        "package spark.views.sample {\n\
         public class SiblingClient {\n\
         public function SiblingClient() { var e:SiblingEvent = new SiblingEvent(); }\n\
         }\n}\n",
    )
    .unwrap();
    let link = compile(&dir, &main).expect("sibling resolves and compiles");
    assert!(
        link.units
            .iter()
            .any(|unit| unit.source_name.ends_with("SiblingEvent.as")),
        "sibling unit must be pulled through the source path: {:?}",
        link.units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
    let client = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("SiblingClient.as"))
        .expect("client unit");
    assert!(
        client
            .deps
            .list
            .iter()
            .any(|d| d.name == flex_ids::QName::parse_any("spark.views.sample.SiblingEvent")),
        "client deps: {:?}",
        client.deps.list.clone()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A sibling referenced only from a bare `trace(…)` statement
/// records no dependency under omit-trace (the reference drops
/// the call at parse time, `NodeFactory.callExpression`), so the
/// sibling unit is not pulled; under debug the trace survives
/// and the static-call receiver edges the sibling in.
#[test]
fn omitted_trace_reference_does_not_pull_sibling() {
    let dir = scratch("traceonly");
    std::fs::write(
        dir.join("Stack1.as"),
        "package {\npublic class Stack1 {\n\
         public static function run():String { return \"caught\"; }\n\
         }\n}\n",
    )
    .unwrap();
    let main = dir.join("Main.as");
    std::fs::write(
        &main,
        "package {\n\
         public class Main {\n\
         public function Main() { trace(Stack1.run()); }\n\
         }\n}\n",
    )
    .unwrap();
    let stripped = compile(&dir, &main).expect("trace-only reference compiles stripped");
    assert!(
        !stripped
            .units
            .iter()
            .any(|u| u.source_name.ends_with("Stack1.as")),
        "omitted trace must not pull the sibling: {:?}",
        stripped
            .units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
    let debugged =
        compile_debug(&dir, &main, true).expect("trace-only reference compiles debugged");
    assert!(
        debugged
            .units
            .iter()
            .any(|u| u.source_name.ends_with("Stack1.as")),
        "kept trace receiver edges the sibling in: {:?}",
        debugged
            .units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dangling_metadata_type_is_not_a_link_error() {
    // Java `resolveExpression` drops unresolved MultiNames silently
    // (`CompilerAPI.java:3766-3777`); `[Event(type=…)]` with a missing
    // package must not fail the compile or leave a dependency.
    let dir = scratch("meta");
    let main = dir.join("MetaClient.as");
    std::fs::write(
        &main,
        "package {\n\
         [Event(name=\"changed\", type=\"assets.styleTest.MissingEvent\")]\n\
         public class MetaClient { public function MetaClient() {} }\n}\n",
    )
    .unwrap();
    let link = compile(&dir, &main).expect("dangling metadata type is dropped");
    let unit = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("MetaClient.as"))
        .expect("unit");
    assert!(
        !unit
            .deps
            .list
            .iter()
            .any(|d| d.name == flex_ids::QName::parse_any("assets.styleTest.MissingEvent")),
        "unresolved metadata type must not remain a dep: {:?}",
        unit.deps.list.clone()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wildcard-imported sibling classes seed the census at parse1 and
/// harvest a driver-model view, exactly like explicit imports
/// (`SourcePath.findFile`, `SourcePath.java:146-163`; the type
/// table's wildcard resolution, `CompilerAPI.java:3387-3410`):
/// a sibling named only through `import helpers.*;` resolves for
/// static watcher roots, while an unmentioned sibling stays out.
#[test]
fn wildcard_import_seeds_sibling_class_view() {
    let dir = scratch("wildseed");
    let pkg = dir.join("helpers");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("Helper.as"),
        "package helpers {\n\
         public class Helper {\n\
         [Bindable(event=\"cfgChange\")]\n\
         public static var cfg:String = \"x\";\n\
         public static function get myStatic():String { return \"y\"; }\n\
         [Bindable]\n\
         public var text:String = \"t\";\n\
         }\n}\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("Unused.as"),
        "package helpers {\npublic class Unused {}\n}\n",
    )
    .unwrap();
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let adapter = MxmlAdapter::with_source_path(source_path);
    let source = Source::inline(
        "Main.mxml",
        mime::MXML,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[import helpers.*; [Bindable] public var dummy:String;]]></fx:Script>\
         <s:Label text=\"{Helper.myStatic}\"/><s:Label text=\"{dummy}\"/>\
         </s:Application>"
            .to_string(),
    );
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    // Stand-in framework row (no SWC census in this harness): keeps
    // the tag check from reporting `s:Label` once the seeded census
    // is non-empty.
    symbols.define_str("spark.components.Label", "label.swc");
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1 wildcard doc");
    let seeded = symbols.lookup_str("helpers.Helper");
    assert!(
        seeded.is_some_and(|loc| loc.ends_with("Helper.as")),
        "wildcard sibling must seed the census: {seeded:?}"
    );
    assert!(
        symbols.lookup_str("helpers.Unused").is_none(),
        "unmentioned wildcard sibling must not seed"
    );
    let (_, info) = unit
        .mxml_components
        .iter()
        .find(|(qname, _)| *qname == flex_ids::QName::parse_any("helpers.Helper"))
        .expect("wildcard sibling view harvested into the driver model");
    let my_static = info
        .properties
        .get("myStatic")
        .expect("static getter trait harvested");
    assert!(
        my_static.is_static && my_static.is_getter,
        "myStatic must read as a static getter: {my_static:?}"
    );
    let cfg = info.properties.get("cfg").expect("cfg trait harvested");
    assert!(
        cfg.bindable_events
            .iter()
            .any(|(event, _)| event == "cfgChange"),
        "cfg bindable event must harvest: {cfg:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Transitive sibling types seed the census through the files
/// that name them, mirroring the reference's unit pull
/// (`CompilerAPI.findDefinition`, `CompilerAPI.java:3230-3268`):
/// the document imports only `helpers.Holder`, but `Holder`'s
/// same-package member type `helpers.Inner` and `Inner`'s
/// explicitly imported `deeppkg.Deep` seed too — cross-unit
/// trait lookups through them (`holder.inner.ro`) depend on it —
/// while a sibling nobody names stays out.
#[test]
fn transitive_sibling_types_seed_the_census() {
    let dir = scratch("transseed");
    let pkg = dir.join("helpers");
    let deep = dir.join("deeppkg");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(
        pkg.join("Holder.as"),
        "package helpers {\n\
         public class Holder {\n\
         public var inner:Inner;\n\
         }\n}\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("Inner.as"),
        "package helpers {\n\
         import deeppkg.Deep;\n\
         public class Inner {\n\
         public function get ro():String { return \"r\"; }\n\
         public var deep:Deep;\n\
         }\n}\n",
    )
    .unwrap();
    std::fs::write(
        deep.join("Deep.as"),
        "package deeppkg {\npublic class Deep {}\n}\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("Unused.as"),
        "package helpers {\npublic class Unused {}\n}\n",
    )
    .unwrap();
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let adapter = MxmlAdapter::with_source_path(source_path);
    let source = Source::inline(
        "Main.mxml",
        mime::MXML,
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[import helpers.Holder; public var holder:Holder;]]></fx:Script>\
         <s:Label id=\"lab\" text=\"x\"/>\
         </s:Application>"
            .to_string(),
    );
    let mut unit = CompilationUnit::for_source(&source);
    let mut symbols = SymbolTable::default();
    symbols.define_str("spark.components.Label", "label.swc");
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1 transitive doc");
    for (qname, file) in [
        ("helpers.Holder", "Holder.as"),
        ("helpers.Inner", "Inner.as"),
        ("deeppkg.Deep", "Deep.as"),
    ] {
        let seeded = symbols.lookup_str(qname);
        assert!(
            seeded.is_some_and(|loc| loc.ends_with(file)),
            "{qname} must seed transitively: {seeded:?}"
        );
    }
    assert!(
        symbols.lookup_str("helpers.Unused").is_none(),
        "unnamed sibling must not seed transitively"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
