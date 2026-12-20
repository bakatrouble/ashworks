//! Synthetic MXML renderer companion source identity (public API
//! only): a named renderer is a real `.mxml` unit in Java and an
//! inline `<fx:Component>` unit is the host-named `host$Class`
//! TextFile unit, so companions carry that Java source identity
//! for the link report and the emitter origin (see
//! `renderer_units::record` in the adapter).

use ash_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use ash_driver::{Driver, LinkInput, NullBenchmark, SwcAdapter};
use ash_prelink::codegen::PreLinkConfig;
use ash_prelink::prelink::DependencyPreLink;
use ash_resolve::{CompileConfig, Source, SourcePath, SubCompiler, SymbolTable, mime};

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

const MAIN_NAMED_RENDERER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
    <mx:List id='list2' itemRenderer='Rend'/>
</s:Application>"#;

const MAIN_INLINE_RENDERER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
    <s:List id='list1'>
        <s:itemRenderer><fx:Component><s:ItemRenderer><s:Label text='{data}'/></s:ItemRenderer></fx:Component></s:itemRenderer>
    </s:List>
</s:Application>"#;

const REND_LABEL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<mx:Label xmlns:mx="library://ns.adobe.com/flex/mx" xmlns:fx="http://ns.adobe.com/mxml/2009" text='{data}'/>"#;

/// Compile `Main.mxml` (plus `extra_files` in the same directory)
/// through the real adapters + PreLink batch.
fn compile_main(dir_name: &str, main_src: &str, extra_files: &[(&str, &str)]) -> LinkInput {
    compile_main_keep(dir_name, main_src, extra_files, false)
}

/// [`compile_main`] with an explicit `-keep-generated-actionscript`
/// configuration on the MXML adapter and the PreLink batch.
fn compile_main_keep(
    dir_name: &str,
    main_src: &str,
    extra_files: &[(&str, &str)],
    keep_generated: bool,
) -> LinkInput {
    let dir = scratch_dir(dir_name);
    let main = dir.join("Main.mxml");
    std::fs::write(&main, main_src).expect("write Main.mxml");
    for (name, text) in extra_files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create extra file parent");
        }
        std::fs::write(&path, text).expect("write extra file");
    }
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let mut asc = AscAdapter::new();
    asc.keep_generated_actionscript = keep_generated;
    let (css, swc) = (CssAdapter::new(), SwcAdapter::new());
    let keep_config = PreLinkConfig {
        keep_generated,
        generated_dir: Some(dir.join("generated")),
        ..PreLinkConfig::default()
    };
    let mxml =
        MxmlAdapter::with_source_path(source_path.clone()).with_keep_generated(keep_config.clone());
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    // Census stub: Application carries the [Frame] factory metadata the
    // loader-role decision harvests (mirrors the framework SWC row).
    let app_stub = dir.join("Application.as");
    std::fs::write(
        &app_stub,
        "package spark.components { [Frame(factoryClass=\"mx.managers.SystemManager\")] public class Application extends SkinnableContainer {} }",
    )
    .expect("write Application stub");
    symbols.define_str("spark.components.Application", &app_stub.to_string_lossy());
    // Presence-only definitions so the now-active component model does
    // not reject the documents' other framework tags as unresolved.
    for qname in "mx.controls.List mx.controls.Label spark.components.List spark.components.Label spark.components.Button spark.components.SkinnableContainer"
        .split_whitespace()
    {
        symbols.define_str(qname, "framework.swc");
    }
    let mut pre = DependencyPreLink::new(source_path).with_config(keep_config);
    let roots = vec![Source::file(&main, mime::MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    std::fs::remove_dir_all(&dir).ok();
    link
}

/// Names of every private-namespace pool entry in `bytes` (the
/// file-internal `<basename>$<ticket>` entry among them).
fn private_ns_names(bytes: &[u8]) -> Vec<String> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("decode ABC");
    let pool = &abc.pool;
    pool.namespaces
        .iter()
        .filter(|(kind, _)| *kind == ash_abc_core::constant_pool::C_PRIVATE_NS)
        .map(|(_, name_idx)| {
            pool.strings
                .get(*name_idx as usize)
                .map_or_default(|s| String::from_utf8_lossy(s).into_owned())
        })
        .collect()
}

/// A named renderer is a real `.mxml` compilation unit in Java
/// (`ImplementationCompiler.java:266-280` returns the original MXML
/// unit): the synthetic companion carries that file as its source
/// identity, so the file-private namespace derives from the real
/// `.mxml` basename, not the `{Class}-generated.as` compile handle.
#[test]
fn named_renderer_carries_real_mxml_source_identity() {
    let link = compile_main(
        "named_renderer_source_identity",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
    );
    let rend = link
        .units
        .iter()
        .find(|u| u.source_name == "Rend-generated.as")
        .expect("synthetic Rend unit");
    let source = rend
        .context
        .get("mxml.extra_source")
        .expect("companion carries its Java source identity");
    assert!(
        source.ends_with("Rend.mxml"),
        "named renderer source is the real .mxml file: {source}"
    );
    let names = private_ns_names(rend.generated.bytes().expect("Rend ABC"));
    assert!(
        names.iter().any(|name| name.starts_with("Rend.mxml$")),
        "file-private namespace derives from the real file: {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("-generated.as$")),
        "no generated-name private namespace may remain: {names:?}"
    );
}

const MAIN_NAMED_RENDERER_PKG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">
    <mx:List id='list2' itemRenderer='pkg.Rend'/>
</s:Application>"#;

/// A qualified named renderer (`pkg.Rend`) is a real `.mxml` unit in
/// package `pkg` in Java: the companion must generate
/// `package pkg { public class Rend }`, not the invalid dotted
/// `public class pkg.Rend` declaration.
#[test]
fn named_renderer_qname_generates_simple_class_name() {
    let link = compile_main(
        "named_renderer_qname",
        MAIN_NAMED_RENDERER_PKG,
        &[("pkg/Rend.mxml", REND_LABEL)],
    );
    let rend = link
        .units
        .iter()
        .find(|u| u.source_name == "pkg.Rend-generated.as")
        .expect("synthetic Rend unit");
    let names = private_ns_names(rend.generated.bytes().expect("Rend ABC"));
    assert!(
        names.iter().any(|name| name.starts_with("Rend.mxml$")),
        "file-private namespace derives from the real file: {names:?}"
    );
}

/// An inline `<fx:Component>` unit's Java `Source` is the host-named
/// `TextFile` (`InterfaceCompiler.java:1436-1439`): report identity
/// `host$Class`, emit origin the host `.mxml` name, so the
/// file-private namespace is `Main.mxml$<ticket>`.
#[test]
fn inline_renderer_carries_host_source_identity() {
    let link = compile_main("inline_renderer_source_identity", MAIN_INLINE_RENDERER, &[]);
    let inner = link
        .units
        .iter()
        .find(|u| u.source_name == "MainInnerClass0-generated.as")
        .expect("synthetic inline unit");
    let source = inner
        .context
        .get("mxml.extra_source")
        .expect("companion carries its Java source identity");
    assert!(
        source.ends_with("Main.mxml$MainInnerClass0"),
        "inline source is host$Class: {source}"
    );
    let emit = inner
        .context
        .get("mxml.extra_emit_source")
        .expect("companion carries its emit source");
    assert!(
        emit.ends_with("Main.mxml") && !emit.contains('$'),
        "emit origin is the host .mxml name: {emit}"
    );
    let names = private_ns_names(inner.generated.bytes().expect("inline ABC"));
    assert!(
        names.iter().any(|name| name.starts_with("Main.mxml$")),
        "file-private namespace derives from the host file: {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("-generated.as$")),
        "no generated-name private namespace may remain: {names:?}"
    );
}
