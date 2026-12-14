//! Synthetic MXML renderer companion units (public API only).
//!
//! A named `itemRenderer` MXML class compiles (in the reference) as its
//! own `MxmlCompiler` unit, generated while the host document is still
//! in analysis (`CompilerAPI.resolveInheritance` staging), even though
//! the port materializes it as a synthetic `{Class}-generated.as`
//! companion source. Its namespace-variable loads therefore take the
//! MXML-document kind (`Namespace(pkg)` QNames, mirroring
//! `EmitOptions::mxml_document` for real document units), not the
//! plain-.as package kind.

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, MxmlAdapter, NullBenchmark,
    Source, SourcePath, SubCompiler, SwcAdapter, SymbolTable, mime,
};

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

const REND_LABEL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<mx:Label xmlns:mx="library://ns.adobe.com/flex/mx" xmlns:fx="http://ns.adobe.com/mxml/2009" text='{data}'/>"#;

/// Namespace kinds of every QName multiname named `mx_internal` in `bytes`.
fn mx_internal_ns_kinds(bytes: &[u8]) -> Vec<u8> {
    let abc = abc::structured::decode_abc(bytes).expect("decode ABC");
    let pool = &abc.pool;
    let mut kinds = Vec::new();
    for mn in &pool.multinames {
        let abc::constant_pool::Multiname::QName { ns, name } = mn else {
            continue;
        };
        let name = pool
            .strings
            .get(*name as usize)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if name == b"mx_internal" {
            kinds.push(pool.namespaces.get(*ns as usize).map_or(0, |(kind, _)| *kind));
        }
    }
    kinds
}

#[test]
fn named_renderer_unit_uses_mxml_document_ns_kind() {
    let dir = scratch_dir("named_renderer_ns_kind");
    let main = dir.join("Main.mxml");
    std::fs::write(&main, MAIN_NAMED_RENDERER).expect("write Main.mxml");
    std::fs::write(dir.join("Rend.mxml"), REND_LABEL).expect("write Rend.mxml");
    let source_path = SourcePath {
        directories: vec![dir.to_string_lossy().into_owned()],
        allow_overlap: false,
    };
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let mxml = MxmlAdapter::with_source_path(source_path.clone());
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![
            &asc as &dyn SubCompiler,
            &mxml,
            &swc,
            &css,
        ],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = DependencyPreLink::new(source_path);
    let roots = vec![Source::file(&main, mime::MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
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
    let kinds = mx_internal_ns_kinds(rend.bytes.as_ref().expect("Rend ABC"));
    assert!(
        kinds.iter().any(|k| *k == abc::constant_pool::C_NAMESPACE),
        "mx_internal loads must use the Namespace kind, got ns kinds {kinds:?}"
    );
    assert!(
        !kinds.contains(&abc::constant_pool::C_PACKAGE_NS),
        "no Package-kind mx_internal load may remain, got {kinds:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
