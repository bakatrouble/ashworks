//! Class-level MXML metadata (`[Event]`, `[Effect]`, `[Exclude]`,
//! `[DefaultProperty]`) on sibling `.as` source classes, exercised
//! through the real driver like the `[Style]` case in
//! `sibling_resolution`: validation folds the sibling through the
//! source-path level before its unit seeds the census, so the
//! source fold must carry the same metadata the SWC harvest does.
//! Hermetic framework stubs mirror `sibling_resolution`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, MxmlAdapter, NullBenchmark,
    Source, SourcePath, SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}public function setStyle(styleProp:String,value:Object):void{}public function registerEffects(effectNames:Array):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-sibling-meta-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define(qname, &path.to_string_lossy());
        }
    }
    for qname in "spark.components.Button spark.components.Label spark.components.SkinnableContainer mx.containers.VBox mx.controls.Button spark.components.Group".split_whitespace() {
        symbols.define(qname, "framework.swc");
    }
    symbols
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex-sibling-meta-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const STAGED: &str = "spark/views/styleTest/StyledThing.as";

fn compile_main(
    dir: &std::path::Path,
    extra_roots: &[&str],
) -> Result<flex_compiler_core::LinkInput, flex_compiler_core::CompileError> {
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let asc = AscAdapter::new().with_source_path(source_path.clone());
    let mxml = MxmlAdapter::with_source_path(source_path.clone());
    let leaked: &'static (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) =
        Box::leak(Box::new((asc, mxml, CssAdapter::new(), SwcAdapter::new())));
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![
            &leaked.0 as &dyn SubCompiler,
            &leaked.1,
            &leaked.3,
            &leaked.2,
        ],
        &mut bench,
    );
    let mut symbols = stub_symbols();
    let mut pre = DependencyPreLink::new(source_path);
    let mut roots = vec![Source::file(dir.join("Main.mxml"), mime::MXML)];
    roots.extend(
        extra_roots
            .iter()
            .map(|name| Source::file(dir.join(name), mime::AS)),
    );
    driver.compile(roots, &mut symbols, &mut pre)
}

/// Stage one sibling class (metadata `meta` lines above the class)
/// plus the document using it; returns the scratch dir. The class
/// extends the `mx.events.EventDispatcher` stub: event wiring emits
/// `temp.addEventListener(...)` in its factory, and the reference
/// (bin-SDK AST mode) errors at the element line when the target
/// type has no such method — with the dispatcher base the declared
/// event compiles and only undeclared attributes are rejected.
fn stage(dir_name: &str, meta: &str, main: &str) -> std::path::PathBuf {
    let dir = scratch_dir(dir_name);
    let pkg = dir.join("spark/views/styleTest");
    std::fs::create_dir_all(&pkg).unwrap();
    let sibling = format!(
        "package spark.views.styleTest {{\n    import mx.events.EventDispatcher;\n{meta}\n    public class StyledThing extends EventDispatcher {{\n        public var content:Array;\n        public function StyledThing() {{}}\n    }}\n}}\n"
    );
    std::fs::write(pkg.join("StyledThing.as"), sibling).unwrap();
    std::fs::write(dir.join("Main.mxml"), main).unwrap();
    dir
}

fn main_doc(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:styleTest=\"spark.views.styleTest.*\">\n    <fx:Script><![CDATA[\n        public function onThing():void {{}}\n    ]]></fx:Script>\n    <fx:Declarations>\n{body}\n    </fx:Declarations>\n</s:Application>\n"
    )
}

#[test]
fn sibling_event_and_effect_attributes_resolve() {
    // Each metadata kind lets its declared attribute compile (with
    // the sibling unit linked) and rejects an undeclared namesake.
    let cases = [
        (
            "Event",
            "event",
            "    [Event(name=\"thingChanged\", type=\"flash.events.Event\")]",
            "thingChanged=\"onThing()\"",
            "nopeChanged=\"onThing()\"",
        ),
        (
            "Effect",
            "effect",
            "    [Effect(name=\"myEffect\", event=\"show\")]",
            "myEffect=\"fxFade\"",
            "nopeEffect=\"fxFade\"",
        ),
    ];
    for (label, dir_name, meta, good_attr, bad_attr) in cases {
        let main = main_doc(&format!(
            "        <styleTest:StyledThing id=\"thing\" {good_attr}/>"
        ));
        let dir = stage(dir_name, meta, &main);
        let compiles_msg = format!("sibling [{label}] attribute compiles");
        let input = compile_main(&dir, &[STAGED]).expect(&compiles_msg);
        assert!(
            input
                .units
                .iter()
                .any(|unit| unit.source_name.ends_with("StyledThing.as")),
            "StyledThing.as unit linked: {:?}",
            input
                .units
                .iter()
                .map(|u| &u.source_name)
                .collect::<Vec<_>>()
        );
        std::fs::write(
            dir.join("Main.mxml"),
            main_doc(&format!(
                "        <styleTest:StyledThing id=\"thing\" {bad_attr}/>"
            )),
        )
        .unwrap();
        let bad_name = bad_attr.split('=').next().expect("attribute has '='");
        let fails_msg = format!("undeclared {} must fail", label.to_lowercase());
        let err = compile_main(&dir, &[STAGED]).expect_err(&fails_msg);
        let rendered = format!("{err:?}");
        assert!(
            rendered.contains(&format!("Cannot resolve attribute '{bad_name}'")),
            "diagnostic names the undeclared {}: {rendered}",
            label.to_lowercase()
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[test]
fn sibling_excluded_style_is_rejected() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\" myStyle=\"12\"/>");
    let dir = stage(
        "exclude",
        "    [Style(name=\"myStyle\", type=\"Number\", inherit=\"no\")]\n    [Exclude(name=\"myStyle\", kind=\"style\")]",
        &main,
    );
    let err = compile_main(&dir, &[STAGED]).expect_err("excluded style must be rejected");
    let rendered = format!("{err:?}");
    assert!(
        rendered.contains("The style 'myStyle' is excluded by type"),
        "diagnostic names the excluded style: {rendered}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sibling_default_property_collects_children() {
    let main = main_doc(
        "        <styleTest:StyledThing id=\"thing\">\n            <s:Label text=\"hi\"/>\n        </styleTest:StyledThing>",
    );
    let dir = stage("defaultprop", "    [DefaultProperty(\"content\")]", &main);
    let input = compile_main(&dir, &[STAGED]).expect("default-property children compile");
    // The child must land on the declared default property, not the
    // generator's `mxmlContent` fallback for a missing view entry.
    let generated = input
        .units
        .iter()
        .filter_map(|unit| unit.generated_text.as_deref())
        .find(|text| text.contains("_Main_StyledThing1_i"))
        .expect("document unit generated");
    assert!(
        generated.contains("temp.content ="),
        "child assigned to the default property: {generated}"
    );
    assert!(
        !generated.contains("temp.mxmlContent"),
        "child must not use the mxmlContent fallback: {generated}"
    );
    assert!(
        input
            .units
            .iter()
            .any(|unit| unit.source_name.ends_with("StyledThing.as")),
        "StyledThing.as unit linked: {:?}",
        input
            .units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Stage one extra sibling file (package `spark.views.styleTest`)
/// plus `Main.mxml` with the given root tag; returns the dir.
fn stage_root(dir_name: &str, file_name: &str, class_text: &str, main: &str) -> std::path::PathBuf {
    let dir = scratch_dir(dir_name);
    let pkg = dir.join("spark/views/styleTest");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join(file_name), class_text).unwrap();
    std::fs::write(dir.join("Main.mxml"), main).unwrap();
    dir
}

fn root_doc(qname: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<{qname} xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:styleTest=\"spark.views.styleTest.*\">\n    <fx:Script><![CDATA[\n        public function onThing():void {{}}\n    ]]></fx:Script>\n</{qname}>\n"
    )
}

/// A sibling root class carrying its own `[Frame(factoryClass)]`:
/// the driver records the factory (its text-scrape fallback covers
/// source roots), and the generated document class must carry the
/// `[Frame(factoryClass)]` line from the merged view.
#[test]
fn sibling_frame_own_class_wires_factory() {
    let root_text = "package spark.views.styleTest {\n    import spark.components.Application;\n    [Frame(factoryClass=\"mx.managers.SystemManager\")]\n    public class RootThing extends Application {\n        public function RootThing() {}\n    }\n}\n";
    let dir = stage_root(
        "frameown",
        "RootThing.as",
        root_text,
        &root_doc("styleTest:RootThing"),
    );
    let input = compile_main(&dir, &["spark/views/styleTest/RootThing.as"])
        .expect("own-[Frame] root compiles");
    let main_unit = input
        .units
        .iter()
        .find(|unit| unit.source_name.ends_with("Main.mxml"))
        .expect("document unit present");
    assert_eq!(
        main_unit.context.get("mxml.frame_factory"),
        Some("mx.managers.SystemManager"),
        "driver frame-factory context records the own-[Frame] factory"
    );
    let generated = main_unit
        .generated_text
        .as_deref()
        .expect("document unit generated");
    assert!(
        generated.contains("[Frame(factoryClass=\"_Main_mx_managers_SystemManager\")]"),
        "generated document carries the factory line: {generated}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `[Frame(factoryClass)]` declared on a source BASE class, root
/// subclass extending it: Java's `getLoaderClass` inherits the
/// metadata up the chain, so both the driver context and the
/// generated lines must resolve through the folded base level.
#[test]
fn sibling_frame_inherited_from_source_base() {
    let dir = scratch_dir("frameinh");
    let pkg = dir.join("spark/views/styleTest");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("BaseFrame.as"),
        "package spark.views.styleTest {\n    import spark.components.Application;\n    [Frame(factoryClass=\"mx.managers.SystemManager\")]\n    public class BaseFrame extends Application {\n        public function BaseFrame() {}\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("RootThing.as"),
        "package spark.views.styleTest {\n    public class RootThing extends BaseFrame {\n        public function RootThing() {}\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("Main.mxml"), root_doc("styleTest:RootThing")).unwrap();
    let input = compile_main(
        &dir,
        &[
            "spark/views/styleTest/RootThing.as",
            "spark/views/styleTest/BaseFrame.as",
        ],
    )
    .expect("inherited-[Frame] root compiles");
    let main_unit = input
        .units
        .iter()
        .find(|unit| unit.source_name.ends_with("Main.mxml"))
        .expect("document unit present");
    assert_eq!(
        main_unit.context.get("mxml.frame_factory"),
        Some("mx.managers.SystemManager"),
        "driver frame-factory context inherits the base [Frame]"
    );
    let generated = main_unit
        .generated_text
        .as_deref()
        .expect("document unit generated");
    assert!(
        generated.contains("[Frame(factoryClass=\"_Main_mx_managers_SystemManager\")]"),
        "generated document carries the inherited factory line: {generated}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// A sibling tagged `[IMXMLObject]` with an `initialized` method,
/// instantiated with an id: the initializer publishes through
/// `initialized(this, id)`, not the id/document property lines.
#[test]
fn sibling_imxmlobject_publishes_via_initialized() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\"/>");
    let dir = stage("imxmlobject", "    [IMXMLObject]", &main);
    // The staged sibling needs the initialized method the tag emits.
    let sibling = dir.join(STAGED);
    let text = std::fs::read_to_string(&sibling).unwrap();
    std::fs::write(
        &sibling,
        text.replace(
            "public function StyledThing() {}",
            "public function StyledThing() {}\n        public function initialized(document:Object, id:String):void {}",
        ),
    )
    .unwrap();
    let input = compile_main(&dir, &[STAGED]).expect("[IMXMLObject] sibling compiles");
    let generated = input
        .units
        .iter()
        .filter_map(|unit| unit.generated_text.as_deref())
        .find(|text| text.contains("_Main_StyledThing1_i"))
        .expect("document unit generated");
    assert!(
        generated.contains("temp.initialized(this, \"thing\")"),
        "id publishes through initialized(): {generated}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// A `[Deprecated]` sibling used as a component tag emits the
/// deprecation warning on the document unit's diagnostics (the
/// SWC-element analogue warns via the same builder check).
#[test]
fn sibling_deprecated_tag_warns() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\"/>");
    let dir = stage(
        "deprecated",
        "    [Deprecated(since=\"4.16\", replacement=\"OtherThing\")]",
        &main,
    );
    let input = compile_main(&dir, &[STAGED]).expect("deprecated sibling compiles");
    let main_unit = input
        .units
        .iter()
        .find(|unit| unit.source_name.ends_with("Main.mxml"))
        .expect("document unit present");
    assert!(
        main_unit
            .diagnostics
            .iter()
            .any(|line| line.contains("has been deprecated since 4.16")),
        "deprecation warning rides diagnostics: {:?}",
        main_unit.diagnostics
    );
    std::fs::remove_dir_all(&dir).ok();
}
