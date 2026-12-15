//! Sibling `.as` resolution through the real driver (public API):
//!
//! * a document whose root tag names a sibling `.as` superclass
//!   resolves that superclass's statics used bare — in `<fx:Script>`
//!   bodies and in bindings alike;
//! * a same-package sibling type used with no import at all
//!   resolves from the staged sources and lands in the link input;
//! * a genuinely missing type still errors.
//!
//! Hermetic: framework stubs mirror `tests/generated_units.rs`;
//! sibling files live in a scratch dir wired as the compile source
//! path (the CLI's `addApplicationParentToSourcePath` shape).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, MxmlAdapter, NullBenchmark,
    Source, SourcePath, SubCompiler, SwcAdapter, SymbolTable, mime,
};

/// Minimal framework stubs (same set as `generated_units`): real
/// `.as` files for the member-table reader plus presence-only
/// definitions for manifest-resolved classes.
fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-sibling-stubs-{}", std::process::id()));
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
    for qname in "spark.components.Button spark.components.Label spark.components.SkinnableContainer mx.containers.VBox mx.controls.Button".split_whitespace() {
        symbols.define(qname, "framework.swc");
    }
    symbols
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex-sibling-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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
    // CLI staging stages component-tag files up front
    // (`stage_mxml_components`); the superclass case passes its
    // sibling the same way so the census carries it by generate.
    let mut roots = vec![Source::file(dir.join("Main.mxml"), mime::MXML)];
    roots.extend(
        extra_roots
            .iter()
            .map(|name| Source::file(dir.join(name), mime::AS)),
    );
    driver.compile(roots, &mut symbols, &mut pre)
}

const BASE_AS: &str = r#"package {
    import spark.components.Application;
    public class Base extends Application {
        public static var myStatic:String = "x";
        public static function greet():String { return "hi"; }
        public function show(v:String):void { }
    }
}
"#;

const SUPERCLASS_MAIN_MXML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<local:Base xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:local="*" xmlns:s="library://ns.adobe.com/flex/spark">
    <fx:Script>
        <![CDATA[
            public function init2():void {
                show(myStatic);
                show(greet());
            }
        ]]>
    </fx:Script>
    <s:Label text="{myStatic}"/>
</local:Base>
"#;

/// The root tag names the sibling superclass; its statics are used
/// bare in the script body and in a binding. Both resolved against
/// the reference (exit 0); the port used to fail the binding at
/// parse1 and the script with `BaseClassNotFound` at generate.
#[test]
fn sibling_superclass_statics_resolve_bare() {
    let dir = scratch_dir("superclass");
    std::fs::write(dir.join("Base.as"), BASE_AS).unwrap();
    std::fs::write(dir.join("Main.mxml"), SUPERCLASS_MAIN_MXML).unwrap();
    let input = compile_main(&dir, &["Base.as"]).expect("sibling superclass document compiles");
    assert!(
        input
            .units
            .iter()
            .any(|unit| unit.source_name.ends_with("Base.as")),
        "Base.as staged as a unit: {:?}",
        input
            .units
            .iter()
            .map(|u| &u.source_name)
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&dir).ok();
}

const HELPER_AS: &str = r#"package {
    public class Helper {
        public var text:String = "x";
        public static function make():String { return "made"; }
    }
}
"#;

const NO_IMPORT_MAIN_MXML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
    <fx:Script>
        <![CDATA[
            public function init2():void {
                var h:Helper = new Helper();
                trace(h.text);
                trace(Helper.make());
            }
        ]]>
    </fx:Script>
    <s:Label text="{Helper.make()}"/>
</s:Application>
"#;

/// Same-package sibling used with no import at all: resolves from
/// the staged source and its unit reaches the link input (the
/// reference compiles it; the port used to exit 1/2 with
/// `Type was not found`).
#[test]
fn same_package_sibling_without_import_resolves() {
    let dir = scratch_dir("noimport");
    std::fs::write(dir.join("Helper.as"), HELPER_AS).unwrap();
    std::fs::write(dir.join("Main.mxml"), NO_IMPORT_MAIN_MXML).unwrap();
    let input = compile_main(&dir, &[]).expect("no-import sibling document compiles");
    assert!(
        input
            .units
            .iter()
            .any(|unit| unit.definitions.iter().any(|def| def == "Helper")),
        "Helper.as unit linked: {:?}",
        input
            .units
            .iter()
            .map(|u| (&u.source_name, &u.definitions))
            .collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&dir).ok();
}

const MISSING_MAIN_MXML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
    <fx:Script>
        <![CDATA[
            public function init2():void {
                var h:Missing = new Missing();
                trace(h);
            }
        ]]>
    </fx:Script>
</s:Application>
"#;

/// Control: a type with no sibling file, import, or SWC definition
/// still errors naming the type (the reference's two diagnostics).
#[test]
fn missing_type_still_errors() {
    let dir = scratch_dir("missing");
    std::fs::write(dir.join("Main.mxml"), MISSING_MAIN_MXML).unwrap();
    let err = compile_main(&dir, &[]).expect_err("missing type must fail");
    let rendered = format!("{err:?}");
    assert!(
        rendered.contains("Missing"),
        "diagnostic names the missing type: {rendered}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
