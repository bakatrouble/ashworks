//! Bindings whose generated binding code carries an invalid member
//! access or store (const member, getter-only, or a name with no slot
//! at the receiver's staticness): the expression/store is ordinary
//! ASC code, so the diagnostic surfaces at the binding element's
//! line through the compile-only line map
//! (`AbstractSyntaxTreeLogAdapter.java:88-119`). One-way reads of
//! valid members stay clean.

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{CompileConfig, Source, SourcePath, SubCompiler, SymbolTable, mime};

/// Minimal framework stubs (same set as `sibling_resolution`).
fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-sibling-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define_str(qname, &path.to_string_lossy());
        }
    }
    for qname in "spark.components.Button spark.components.Label spark.components.SkinnableContainer mx.containers.VBox mx.controls.Button".split_whitespace() {
        symbols.define_str(qname, "framework.swc");
    }
    symbols
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-constbind-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_siblings(dir: &std::path::Path) {
    let pkg = dir.join("helpers");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(
        pkg.join("Holder.as"),
        "package helpers {\npublic class Holder {\npublic var field:int;\npublic static const SK:int = 2;\nprivate var priv:int;\npublic static function SM():void {}\npublic var inner:Inner;\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        pkg.join("Inner.as"),
        "package helpers {\npublic class Inner {\npublic const KS:String = \"k\";\n}\n}\n",
    )
    .unwrap();
}

fn compile_doc(dir: &std::path::Path, text: &str) -> Result<String, String> {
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
    let roots = vec![Source::inline("Main.mxml", mime::MXML, text.to_string())];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .map(|_| "ok".to_string())
        .map_err(|e| e.to_string())
}

fn doc(binding: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\n\
         <fx:Script><![CDATA[\n\
         import helpers.Holder;\n\
         public var holder:Holder;\n\
         ]]></fx:Script>\n\
         <s:Label id=\"lab\" text=\"{binding}\"/>\n\
         </s:Application>"
    )
}

const CONST_MESSAGE: &str = "Illegal assignment to a variable specified as constant.";

#[test]
fn twoway_binding_to_transitive_const_surfaces_const_error() {
    let dir = scratch_dir("twoway");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("@{holder.inner.KS}"))
        .expect_err("two-way reverse store to a const member must error");
    assert_eq!(
        err.matches(CONST_MESSAGE).count(),
        1,
        "const diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn twoway_binding_static_via_instance_surfaces_undefined() {
    // The generated reverse store `holder.SK = …` finds no slot
    // on the instance receiver (possibly-undefined, surfaced at
    // the element line like the read-only/const stores).
    let dir = scratch_dir("twowayundef");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("@{holder.SK}"))
        .expect_err("two-way reverse store to a static through an instance must error");
    assert_eq!(
        err.matches(
            "Access of possibly undefined property SK through a reference with static type helpers:Holder."
        )
        .count(),
        1,
        "undefined diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn twoway_binding_instance_via_class_surfaces_undefined() {
    let dir = scratch_dir("twowayundefclass");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("@{Holder.field}"))
        .expect_err("two-way reverse store to an instance member via the class must error");
    assert_eq!(
        err.matches(
            "Access of possibly undefined property field through a reference with static type Class."
        )
        .count(),
        1,
        "undefined diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oneway_binding_to_transitive_const_compiles() {
    let dir = scratch_dir("oneway");
    write_siblings(&dir);
    let ok = compile_doc(&dir, &doc("{holder.inner.KS}")).expect("one-way const read compiles");
    assert_eq!(ok, "ok");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oneway_binding_static_via_instance_surfaces_undefined() {
    let dir = scratch_dir("onewaystatic");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("{holder.SK}"))
        .expect_err("one-way read of a static member through an instance must error");
    assert_eq!(
        err.matches(
            "Access of possibly undefined property SK through a reference with static type helpers:Holder."
        )
        .count(),
        1,
        "undefined diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oneway_binding_instance_via_class_surfaces_undefined() {
    let dir = scratch_dir("onewayclass");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("{Holder.field}"))
        .expect_err("one-way read of an instance member through the class must error");
    assert_eq!(
        err.matches(
            "Access of possibly undefined property field through a reference with static type Class."
        )
        .count(),
        1,
        "undefined diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oneway_binding_private_member_surfaces_inaccessible() {
    let dir = scratch_dir("onewaypriv");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("{holder.priv}"))
        .expect_err("one-way read of a private member from outside must error");
    assert_eq!(
        err.matches(
            "Attempted access of inaccessible property priv through a reference with static type helpers:Holder."
        )
        .count(),
        1,
        "inaccessible diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn oneway_binding_static_call_via_instance_surfaces_undefined() {
    let dir = scratch_dir("onewaycall");
    write_siblings(&dir);
    let err = compile_doc(&dir, &doc("{holder.SM()}"))
        .expect_err("one-way call of a static method through an instance must error");
    assert_eq!(
        err.matches(
            "Call to a possibly undefined method SM through a reference with static type helpers:Holder."
        )
        .count(),
        1,
        "undefined-method diagnostic must surface once at the element line:\n{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
