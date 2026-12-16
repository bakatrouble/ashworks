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
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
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

fn compile_main(
    dir: &std::path::Path,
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
    let staged = "spark/views/styleTest/StyledThing.as";
    let roots = vec![
        Source::file(dir.join("Main.mxml"), mime::MXML),
        Source::file(dir.join(staged), mime::AS),
    ];
    driver.compile(roots, &mut symbols, &mut pre)
}

/// Stage one sibling class (metadata `meta` lines above the class)
/// plus the document using it; returns the scratch dir.
fn stage(dir_name: &str, meta: &str, main: &str) -> std::path::PathBuf {
    let dir = scratch_dir(dir_name);
    let pkg = dir.join("spark/views/styleTest");
    std::fs::create_dir_all(&pkg).unwrap();
    let sibling = format!(
        "package spark.views.styleTest {{\n{meta}\n    public class StyledThing {{\n        public var content:Array;\n        public function StyledThing() {{}}\n    }}\n}}\n"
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
fn sibling_event_attribute_resolves() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\" thingChanged=\"onThing()\"/>");
    let dir = stage(
        "event",
        "    [Event(name=\"thingChanged\", type=\"flash.events.Event\")]",
        &main,
    );
    let input = compile_main(&dir).expect("sibling [Event] attribute compiles");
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
        main_doc("        <styleTest:StyledThing id=\"thing\" nopeChanged=\"onThing()\"/>"),
    )
    .unwrap();
    let err = compile_main(&dir).expect_err("undeclared event must fail");
    let rendered = format!("{err:?}");
    assert!(
        rendered.contains("Cannot resolve attribute 'nopeChanged'"),
        "diagnostic names the undeclared event: {rendered}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sibling_effect_attribute_resolves() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\" myEffect=\"fxFade\"/>");
    let dir = stage(
        "effect",
        "    [Effect(name=\"myEffect\", event=\"show\")]",
        &main,
    );
    let input = compile_main(&dir).expect("sibling [Effect] attribute compiles");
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
        main_doc("        <styleTest:StyledThing id=\"thing\" nopeEffect=\"fxFade\"/>"),
    )
    .unwrap();
    let err = compile_main(&dir).expect_err("undeclared effect must fail");
    let rendered = format!("{err:?}");
    assert!(
        rendered.contains("Cannot resolve attribute 'nopeEffect'"),
        "diagnostic names the undeclared effect: {rendered}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sibling_excluded_style_is_rejected() {
    let main = main_doc("        <styleTest:StyledThing id=\"thing\" myStyle=\"12\"/>");
    let dir = stage(
        "exclude",
        "    [Style(name=\"myStyle\", type=\"Number\", inherit=\"no\")]\n    [Exclude(name=\"myStyle\", kind=\"style\")]",
        &main,
    );
    let err = compile_main(&dir).expect_err("excluded style must be rejected");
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
    let input = compile_main(&dir).expect("default-property children compile");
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
