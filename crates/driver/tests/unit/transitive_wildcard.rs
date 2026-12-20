//! Transitive sibling wildcard member types: a sibling class
//! reached only through another sibling file's wildcard import
//! (`import dep.*` in `Holder.as`, member typed `Other`) resolves
//! in the merged component views — the type-table candidates rule
//! (`CompilerAPI.hasDefinition`, `CompilerAPI.java:3398-3410`).

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use flex_as3::adapters::MxmlAdapter;
use flex_resolve::resolve::{
    AbcCache, AbcMemberTables, component_info_with_sources, source_class_extent,
};
use flex_resolve::{CompilationUnit, Source, SourcePath, SubCompiler, SymbolTable, mime};

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-transwild-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn wildcard_imported_member_type_resolves_to_wildcard_package() {
    // `Holder.as` reaches `Other` only through its own wildcard
    // import (`import dep.*`): the sibling type resolver must
    // qualify the member type as `dep.Other` (type-table
    // candidates, `CompilerAPI.java:3398-3410`), not fall back to
    // the file's own package — otherwise `{h.other.text}` keeps
    // the skeleton watcher util. Both harvest paths agree: the
    // catalog-threaded fold and the uncatalogued extent helper.
    let dir = scratch("transwild");
    let pkg = dir.join("helpers");
    let dep = dir.join("dep");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::create_dir_all(&dep).unwrap();
    std::fs::write(
        pkg.join("Holder.as"),
        "package helpers {\n\
         import dep.*;\n\
         public class Holder {\n\
         public var other:Other;\n\
         }\n}\n",
    )
    .unwrap();
    std::fs::write(
        dep.join("Other.as"),
        "package dep {\n\
         [Bindable]\n\
         public class Other {\n\
         public var text:String = \"x\";\n\
         }\n}\n",
    )
    .unwrap();
    let holder_file = pkg.join("Holder.as");
    let (extent, _, _) = source_class_extent(&holder_file.to_string_lossy(), "helpers.Holder")
        .expect("Holder extent folds");
    assert_eq!(
        extent.properties["other"].type_name.as_deref(),
        Some("dep.Other"),
        "extent member type must resolve through the wildcard import"
    );

    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let adapter = MxmlAdapter::with_source_path(source_path.clone());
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
        .expect("parse1 wildcard doc");
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let info = component_info_with_sources(&tables, &cache, Some(&source_path), "helpers.Holder")
        .expect("Holder view folds");
    assert_eq!(
        info.properties["other"].type_name.as_deref(),
        Some("dep.Other"),
        "catalog fold must resolve the wildcard member type"
    );
    let other = component_info_with_sources(&tables, &cache, Some(&source_path), "dep.Other")
        .expect("dep.Other view folds transitively");
    assert!(
        other.properties.contains_key("text"),
        "dep.Other traits must harvest: {:?}",
        other.properties.keys().collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
