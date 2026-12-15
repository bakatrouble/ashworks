//! Same-package sibling `.as` resolution through `SourcePath`
//! (AdvancedStyleClientTests shape, public API only).
//!
//! Java `CompilerAPI.findDefinition` (`:3230-3268`) searches the source
//! list/source path before the SWC context, so a sibling file in a
//! framework-prefixed package (`spark.views.styleTest.ADVStyleTestEvent`)
//! resolves and is pulled as its own compilation unit.

use flex_compiler_core::{
    AscAdapter, CompileConfig, DependencyPreLink, Driver, LinkInput, NullBenchmark, Source,
    SourcePath, SubCompiler, SymbolTable, mime,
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
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let asc = AscAdapter::new().with_source_path(source_path.clone());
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
        .map_err(|err| err.to_string())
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
            .dependencies
            .iter()
            .any(|d| d == "spark.views.sample.SiblingEvent"),
        "client deps: {:?}",
        client.dependencies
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
            .dependencies
            .iter()
            .any(|d| d == "assets.styleTest.MissingEvent"),
        "unresolved metadata type must not remain a dep: {:?}",
        unit.dependencies
    );
    let _ = std::fs::remove_dir_all(&dir);
}
