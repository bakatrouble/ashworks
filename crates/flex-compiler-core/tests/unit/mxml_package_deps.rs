//! MXML package-form children are dependencies of the document unit
//! (public API only).
//!
//! `<f:x0/>` under `xmlns:f="fxg.views.*"` generates `fxg.views.x0`; when the
//! source path provides that class the document must depend on it, so the
//! link's reach walk and the movie asset block see the view.

use flex_compiler_core::{
    CompilationUnit, CompilerContext, MxmlAdapter, Source, SourcePath, SubCompiler, Workflow, mime,
};

const GOOD_X0: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><Rect x=\"10\" y=\"10\" width=\"50\" height=\"50\"/></Graphic>";

fn empty_unit(name: &str) -> CompilationUnit {
    CompilationUnit {
        source_name: name.to_string(),
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: Vec::new(),
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

#[test]
fn package_form_view_becomes_a_unit_dependency() {
    let dir = std::env::temp_dir().join(format!("flex-mxml-deps-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("fxg/views")).expect("temp dir");
    std::fs::write(dir.join("fxg/views/x0.fxg"), GOOD_X0).expect("temp fxg");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .expect("temp mxml");
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let adapter = MxmlAdapter::with_source_path(source_path);
    let mut unit = empty_unit("Main.mxml");
    let mut symbols = flex_compiler_core::SymbolTable::default();
    adapter
        .generate(&Source::file(&main, mime::MXML), &mut unit, &mut symbols)
        .expect("view document generates");
    assert!(
        unit.dependencies.iter().any(|dep| dep == "fxg.views.x0"),
        "dependencies: {:?}",
        unit.dependencies
    );
    std::fs::remove_dir_all(&dir).ok();
}
