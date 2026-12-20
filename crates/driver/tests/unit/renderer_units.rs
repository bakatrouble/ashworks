//! Synthetic MXML renderer companion units (public API only).
//!
//! A named `itemRenderer` MXML class compiles (in the reference) as its
//! own `MxmlCompiler` unit, generated while the host document is still
//! in analysis (`CompilerAPI.resolveInheritance` staging), even though
//! the port materializes it as a synthetic `{Class}-generated.as`
//! companion source. Its namespace-variable loads therefore take the
//! MXML-document kind (`Namespace(pkg)` QNames, mirroring
//! `EmitOptions::mxml_document` for real document units), not the
//! plain-.as package kind, and its class keeps an allocated script
//! slot. An inline `<fx:Component>` companion is the opposite
//! staging: `InterfaceCompiler` adds it as a generated source of the
//! host with the host-typed `outerDocument` var, so both the inline
//! class and its host document class publish through slot `0`.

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
        std::fs::write(dir.join(name), text).expect("write extra file");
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
        // `implements mx.core.IUIComponent` mirrors the real
        // hierarchy (Application → … → UIComponent → IUIComponent):
        // the source-class view harvest folds this stub, and the
        // visual-root decision reads the ancestor closure.
        "package spark.components { [Frame(factoryClass=\"mx.managers.SystemManager\")] public class Application extends SkinnableContainer implements mx.core.IUIComponent {} }",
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

/// Namespace kinds of every QName multiname named `mx_internal` in `bytes`.
fn mx_internal_ns_kinds(bytes: &[u8]) -> Vec<u8> {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("decode ABC");
    let pool = &abc.pool;
    let mut kinds = Vec::new();
    for mn in &pool.multinames {
        let ash_abc_core::constant_pool::Multiname::QName { ns, name } = mn else {
            continue;
        };
        let name = pool
            .strings
            .get(*name as usize)
            .map_or_default(Vec::as_slice);
        if name == b"mx_internal" {
            kinds.push(
                pool.namespaces
                    .get(*ns as usize)
                    .map_or(0, |(kind, _)| *kind),
            );
        }
    }
    kinds
}

/// Script-trait slot id of the class trait naming `class_name` in `bytes`.
fn script_class_slot(bytes: &[u8], class_name: &str) -> u32 {
    let abc = ash_abc_core::structured::decode_abc(bytes).expect("decode ABC");
    let pool = &abc.pool;
    let name_of = |idx: u32| {
        pool.strings
            .get(idx as usize)
            .map_or_default(|s| String::from_utf8_lossy(s).into_owned())
    };
    for script in &abc.scripts {
        for tr in &script.traits {
            if tr.kind & 0x0f != 4 {
                continue;
            }
            let ash_abc_core::constant_pool::Multiname::QName { name, .. } = pool
                .multinames
                .get(tr.name as usize)
                .expect("trait multiname")
            else {
                continue;
            };
            if name_of(*name) == class_name {
                return tr.slot_or_disp;
            }
        }
    }
    panic!("no script class trait for {class_name}");
}

#[test]
fn named_renderer_unit_uses_mxml_document_ns_kind() {
    let link = compile_main(
        "named_renderer_ns_kind",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
    );
    let rend = link
        .units
        .iter()
        .find(|u| u.source_name == "Rend-generated.as")
        .expect("synthetic Rend unit");
    assert_eq!(
        rend.context.get("mxml.extra_document"),
        Some("true"),
        "driver must flag the synthetic renderer unit as an MXML document"
    );
    let kinds = mx_internal_ns_kinds(rend.generated.bytes().expect("Rend ABC"));
    assert!(
        kinds.contains(&ash_abc_core::constant_pool::C_NAMESPACE),
        "mx_internal loads must use the Namespace kind, got ns kinds {kinds:?}"
    );
    assert!(
        !kinds.contains(&ash_abc_core::constant_pool::C_PACKAGE_NS),
        "no Package-kind mx_internal load may remain, got {kinds:?}"
    );
}

#[test]
fn named_renderer_keeps_allocated_slot_and_host_stays_normal() {
    let link = compile_main(
        "named_renderer_slot",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
    );
    let rend = link
        .units
        .iter()
        .find(|u| u.source_name == "Rend-generated.as")
        .expect("synthetic Rend unit");
    assert_eq!(
        rend.context.get("mxml.extra_early"),
        Some("true"),
        "file-backed renderer unit must be flagged early-generated"
    );
    assert_eq!(
        script_class_slot(rend.generated.bytes().expect("Rend ABC"), "Rend"),
        1,
        "named renderer class keeps its allocated script slot"
    );
    let main = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("Main.mxml"))
        .expect("Main unit");
    assert!(
        !main
            .deps
            .placeholders
            .contains(&ash_ids::QName::parse_any("Main")),
        "named-only host must not become a placeholder: {:?}",
        main.deps.placeholders
    );
    assert_eq!(
        script_class_slot(main.generated.bytes().expect("Main ABC"), "Main"),
        1
    );
}

#[test]
fn inline_renderer_makes_host_a_placeholder() {
    let link = compile_main("inline_renderer_slot", MAIN_INLINE_RENDERER, &[]);
    let main = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("Main.mxml"))
        .expect("Main unit");
    assert!(
        main.deps
            .placeholders
            .contains(&ash_ids::QName::parse_any("Main")),
        "inline companion must forward-register the host class: {:?}",
        main.deps.placeholders
    );
    assert_eq!(
        script_class_slot(main.generated.bytes().expect("Main ABC"), "Main"),
        0,
        "host with an inline component publishes through slot 0"
    );
    let inner = link
        .units
        .iter()
        .find(|u| u.source_name == "MainInnerClass0-generated.as")
        .expect("synthetic inline unit");
    assert_eq!(
        inner.context.get("mxml.extra_early"),
        None,
        "inline companion must not be flagged early-generated"
    );
    assert_eq!(
        script_class_slot(
            inner.generated.bytes().expect("inline ABC"),
            "MainInnerClass0"
        ),
        0
    );
}

/// Under `-keep-generated-actionscript` the generated directory
/// is set (`ToolsConfiguration.java:240-265`), and the MXML
/// styles source is named inside it
/// (`StylesContainer.java:753-775`); without the flag the styles
/// source keeps its bare name. The name surfaces verbatim in the
/// link report script inventory.
#[test]
fn keep_generated_styles_unit_uses_generated_dir_name() {
    let kept = compile_main_keep(
        "keepgen_styles_name",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
        true,
    );
    let styles = kept
        .units
        .iter()
        .find(|u| u.source_name.ends_with("_Main_Styles.as"))
        .expect("styles unit");
    assert!(
        styles.source_name.contains("generated"),
        "kept styles unit must be named in the generated dir: {}",
        styles.source_name
    );
    let plain = compile_main_keep(
        "nokeep_styles_name",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
        false,
    );
    let styles = plain
        .units
        .iter()
        .find(|u| u.source_name.ends_with("_Main_Styles.as"))
        .expect("styles unit");
    assert_eq!(styles.source_name, "_Main_Styles.as");
}

/// `-keep-generated-actionscript` forces AST generation off in the
/// reference (`CompilerConfiguration.java:1067-1071` ->
/// `ImplementationCompiler.java:200-225`): the generated document
/// class is then compiled from its generated *text*, so its
/// `mx_internal` namespace-variable loads take the plain-.as
/// `Package(pkg)` kind, not the AST-built `Namespace(pkg)` kind.
/// The same gate covers synthetic renderer companion units
/// (`InterfaceCompiler` branches on the same flag).
#[test]
fn keep_generated_document_uses_package_ns_kind() {
    let link = compile_main_keep(
        "keepgen_ns_kind",
        MAIN_NAMED_RENDERER,
        &[("Rend.mxml", REND_LABEL)],
        true,
    );
    let main = link
        .units
        .iter()
        .find(|u| u.source_name.ends_with("Main.mxml"))
        .expect("Main unit");
    let kinds = mx_internal_ns_kinds(main.generated.bytes().expect("Main ABC"));
    assert!(
        kinds.contains(&ash_abc_core::constant_pool::C_PACKAGE_NS),
        "kept-generated document must use the Package kind, got {kinds:?}"
    );
    assert!(
        !kinds.contains(&ash_abc_core::constant_pool::C_NAMESPACE),
        "no Namespace-kind mx_internal load may remain, got {kinds:?}"
    );
    let rend = link
        .units
        .iter()
        .find(|u| u.source_name == "Rend-generated.as")
        .expect("synthetic Rend unit");
    let kinds = mx_internal_ns_kinds(rend.generated.bytes().expect("Rend ABC"));
    assert!(
        kinds.contains(&ash_abc_core::constant_pool::C_PACKAGE_NS),
        "kept-generated renderer must use the Package kind, got {kinds:?}"
    );
    assert!(
        !kinds.contains(&ash_abc_core::constant_pool::C_NAMESPACE),
        "no Namespace-kind mx_internal load may remain, got {kinds:?}"
    );
}
