//! Component-view regression over the real framework SWCs (needs
//! `FLEX_HOME`; skipped without it, same precedent as `abc_vector`).
//!
//! The MXML builder validates attributes against these merged views, so
//! the walk must reach through the whole inheritance chain: `Button`
//! carries `ButtonBase`'s default property and styles, `UIComponent`'s
//! effects and percent-proxied `width`, and playerglobal's read-only
//! `numChildren`.

use flex_as3::adapters::MxmlAdapter;
use flex_resolve::resolve::{AbcCache, AbcMemberTables, component_info};
use flex_resolve::{CompilationUnit, Source, SubCompiler, SymbolTable, mime};
use std::collections::HashSet;

fn flexlib() -> Option<String> {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        return None;
    }
    Some(format!("{flex}/frameworks/libs"))
}

fn seeded_symbols(flex: &str) -> SymbolTable {
    fn seed_from(swc: &str, symbols: &mut SymbolTable) {
        use std::io::Read;
        let bytes = std::fs::read(swc).unwrap();
        let cursor = std::io::Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let mut catalog = String::new();
        archive
            .by_name("catalog.xml")
            .unwrap()
            .read_to_string(&mut catalog)
            .unwrap();
        for chunk in catalog.split("script name=\"").skip(1) {
            let end = chunk.find('"').unwrap_or(chunk.len());
            symbols.define_str(&chunk[..end].replace('/', "."), swc);
        }
    }

    let mut symbols = SymbolTable::default();
    seed_from(&format!("{flex}/spark.swc"), &mut symbols);
    seed_from(&format!("{flex}/advancedgrids.swc"), &mut symbols);
    seed_from(&format!("{flex}/framework.swc"), &mut symbols);
    seed_from(&format!("{flex}/mx/mx.swc"), &mut symbols);
    seed_from(
        &format!("{flex}/player/10.2/playerglobal.swc"),
        &mut symbols,
    );
    symbols
}

fn view(qname: &str) -> Option<flex_mxml::r#gen::ComponentInfo> {
    let flex = flexlib()?;
    let symbols = seeded_symbols(&flex);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    component_info(&tables, &cache, qname)
}

#[test]
fn button_view_merges_chain() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP component_info_button: no FLEX_HOME");
        return;
    };
    let _ = flex;
    let info = view("spark.components.Button").expect("button view");
    assert_eq!(info.default_property.as_deref(), Some("label"));
    let width = info.properties.get("width").expect("width");
    assert_eq!(width.type_name.as_deref(), Some("Number"));
    assert!(width.writable);
    assert!(width.percent_proxy);
    let num_children = info.properties.get("numChildren").expect("numChildren");
    assert!(!num_children.writable, "getter-only must be read-only");
    assert!(info.styles.contains_key("color"));
    assert!(info.styles.contains_key("textAlign"));
    assert!(
        info.excludes
            .iter()
            .any(|(name, kind)| name == "textAlign" && kind == "style"),
        "textAlign exclusion"
    );
    assert!(info.effects.contains("showEffect"));
    assert!(info.ancestors.contains("mx.core.UIComponent"));
    assert!(
        info.ancestors
            .contains("flash.display.DisplayObjectContainer")
    );
}

#[test]
fn layered_component_tags_collect_views() {
    // `SyntaxAnalyzer.traverse` splices `fx:DesignLayer` children
    // into the parent in place of the layer node
    // (`SyntaxAnalyzer.java:490-518`), so parse1's component-model
    // collection must descend through layers: a doubly-layered
    // `Button` collects its merged view (and with it
    // `mx.core.IVisualElement` assignability) exactly like a direct
    // child, instead of leaving the root default-property check
    // with existence but no type.
    let Some(flex) = flexlib() else {
        eprintln!("SKIP layered_component_tags_collect_views: no FLEX_HOME");
        return;
    };
    let mut symbols = seeded_symbols(&flex);
    let source = Source::inline(
        "LayeredProbe.mxml",
        mime::MXML,
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:DesignLayer id='outer' visible='false'>\
         <fx:DesignLayer id='inner'><s:Button id='btn'/></fx:DesignLayer>\
         </fx:DesignLayer></s:Group>"
            .to_string(),
    );
    let adapter = MxmlAdapter::new();
    let mut unit = CompilationUnit::for_source(&source);
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("parse1 layered doc");
    let button = unit
        .mxml_components
        .iter()
        .find(|(qname, _)| *qname == flex_ids::QName::parse_any("spark.components.Button"))
        .unwrap_or_else(|| {
            panic!(
                "layered Button view missing: {:?}",
                unit.mxml_components
                    .iter()
                    .map(|(q, _)| q)
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        button.1.ancestors.contains("mx.core.IVisualElement"),
        "layered Button view must carry IVisualElement assignability"
    );
}

#[test]
fn label_defaults_to_text() {
    if flexlib().is_none() {
        eprintln!("SKIP component_info_label: no FLEX_HOME");
        return;
    }
    let info = view("spark.components.Label").expect("label view");
    assert_eq!(info.default_property.as_deref(), Some("text"));
}

#[test]
fn unknown_class_has_no_view() {
    if flexlib().is_none() {
        eprintln!("SKIP component_info_unknown: no FLEX_HOME");
        return;
    }
    assert!(view("spark.components.NoSuchComponent").is_none());
    assert!(view("NoSuchClass").is_none());
}

#[test]
fn olap_name_writable_through_interface_getter() {
    // `IOLAPElement` declares only `get name` (IOLAPElement.as:83);
    // the setter lives on `OLAPElement` (OLAPElement.as:157). Java
    // pairs a getter with a superclass setter before deciding
    // read-only (`TypeTable.java:349-395,927-937`), so `name` is
    // writable on the OLAP element classes even though the interface
    // walk visits the getter first.
    if flexlib().is_none() {
        eprintln!("SKIP component_info_olap_name: no FLEX_HOME");
        return;
    }
    for qname in [
        "mx.olap.OLAPDimension",
        "mx.olap.OLAPAttribute",
        "mx.olap.OLAPHierarchy",
    ] {
        let info = view(qname).unwrap_or_else(|| panic!("{qname} view"));
        let name = info
            .properties
            .get("name")
            .unwrap_or_else(|| panic!("{qname}.name"));
        assert!(name.writable, "{qname}.name must be writable");
        assert_eq!(
            name.type_name.as_deref(),
            Some("String"),
            "{qname}.name type"
        );
    }
}

#[test]
fn sibling_source_class_folds_traits() {
    // A source-path `.as` class folds like an SWC class (Java's
    // type table holds both): bindable/static/getter traits and
    // method return types readable by the watcher walk. Hermetic:
    // no FLEX_HOME needed, the definition is a temp `.as` file.
    let dir = std::env::temp_dir().join(format!("flex_core_sibling_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("Helper.as");
    std::fs::write(
        &file,
        "package pkg { \
         public class Helper extends Object { \
           [Bindable] public var text:String; \
           public static function get myStatic():String { return \"x\"; } \
           [Bindable] public static var cfg:String = \"c\"; \
           [Bindable(event=\"renamed\")] public var other:String; \
           public function getStr():String { return text; } \
           public function getUntyped() { return \"u\"; } \
         } }",
    )
    .expect("write Helper.as");
    let mut symbols = SymbolTable::default();
    symbols.define_str("pkg.Helper", &file.to_string_lossy());
    symbols.define_str("Object", "playerglobal.swc");
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let info = component_info(&tables, &cache, "pkg.Helper").expect("sibling view");
    let text = info.properties.get("text").expect("text");
    assert_eq!(text.type_name.as_deref(), Some("String"));
    assert!(text.writable && text.bindable);
    assert_eq!(
        text.bindable_events,
        vec![("propertyChange".to_string(), true)]
    );
    let my_static = info.properties.get("myStatic").expect("myStatic");
    assert!(my_static.is_static && my_static.is_getter && !my_static.writable);
    let cfg = info.properties.get("cfg").expect("cfg");
    assert!(cfg.is_static && cfg.bindable && cfg.writable);
    let other = info.properties.get("other").expect("other");
    assert_eq!(other.bindable_events, vec![("renamed".to_string(), true)]);
    assert!(info.methods.contains("getStr"));
    assert_eq!(
        info.method_return_types.get("getStr").map(String::as_str),
        Some("String")
    );
    assert!(info.methods.contains("getUntyped"));
    assert!(!info.method_return_types.contains_key("getUntyped"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn member_names_stay_strings_for_asc() {
    // The ASC `ClassCatalog` view over the same tables keeps working
    // (member-name projection for `bare_member_found`).
    use asc_semantics::typed::ClassCatalog;
    let Some(flex) = flexlib() else {
        eprintln!("SKIP member_names: no FLEX_HOME");
        return;
    };
    let _ = flex;
    let symbols = seeded_symbols(&flexlib().unwrap());
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let view = tables
        .class_view("spark.components.Button")
        .expect("button class view");
    // Single level only (the ASC caller walks the chain itself):
    // Button's own `emphasized` is present, ButtonBase's `label` is not.
    assert!(view.members.contains(&"emphasized".to_string()));
    assert!(!view.members.contains(&"label".to_string()));
    let _ = HashSet::<String>::new();
}
