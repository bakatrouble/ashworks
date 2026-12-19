//! Watcher-setup dependency recording (public API only): a unit
//! whose generated code loads its own `_XWatcherSetupUtil` by name
//! gains an expression dep on that watcher class; other units (and
//! other watcher names) gain nothing.

use flex_compiler_core::{CompilationUnit, CompilerContext, Workflow, codegen};

fn unit(name: &str, definitions: &[&str]) -> CompilationUnit {
    CompilationUnit {
        source_name: name.into(),
        unit_id: None,
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        defs: flex_compiler_core::Defs {
            list: definitions
                .iter()
                .map(|d| {
                    flex_compiler_core::Definition::new(
                        flex_ids::QName::parse_any(d),
                        flex_compiler_core::DefKind::TopLevel,
                        None,
                    )
                })
                .collect(),
            ..flex_compiler_core::Defs::default()
        },
        deps: flex_compiler_core::Deps::default(),
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

#[test]
fn own_watcher_reference_records_expression_dep() {
    // Inline-renderer shape: the extra unit defines
    // `MainInnerClass0` and its generated code loads
    // `_MainInnerClass0WatcherSetupUtil` by name.
    let mut unit = unit("MainInnerClass0-generated.as", &["MainInnerClass0"]);
    let text = "var watcherSetupUtilClass:Object = \
                getDefinitionByName(\"_MainInnerClass0WatcherSetupUtil\");";
    codegen::record_watcher_dependency(&mut unit, text);
    assert_eq!(
        unit.deps.names().map(|q| q.to_string()).collect::<Vec<_>>(),
        ["_MainInnerClass0WatcherSetupUtil"]
    );
    assert_eq!(
        unit.deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect::<Vec<_>>(),
        ["e"]
    );
}

#[test]
fn other_watcher_reference_records_nothing() {
    // A different document's watcher name is not this unit's own
    // generated dep (the host-attribution rule: each watcher edge
    // lives on the unit defining its host class).
    let mut unit = unit("Main-generated.as", &["Main"]);
    let text = "var c:Object = getDefinitionByName(\"_MyRendererWatcherSetupUtil\");";
    codegen::record_watcher_dependency(&mut unit, text);
    assert!(unit.deps.list.is_empty(), "{:?}", unit.deps.list.clone());
}

#[test]
fn packaged_class_watcher_name_is_sanitized() {
    let mut unit = unit("Foo.as", &["com.example.Foo"]);
    let text = "var c:Object = getDefinitionByName(\"_com_example_FooWatcherSetupUtil\");";
    codegen::record_watcher_dependency(&mut unit, text);
    assert_eq!(
        unit.deps.names().map(|q| q.to_string()).collect::<Vec<_>>(),
        ["_com_example_FooWatcherSetupUtil"]
    );
}
