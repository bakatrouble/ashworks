//! Watcher-setup dependency recording (public API only): a unit
//! whose generated code loads its own `_XWatcherSetupUtil` by name
//! gains an expression dep on that watcher class; other units (and
//! other watcher names) gain nothing.

use flex_prelink::codegen;
use flex_resolve::{CompilationUnit, CompilerContext, Workflow};

fn unit(name: &str, definitions: &[&str]) -> CompilationUnit {
    CompilationUnit {
        source_name: name.into(),
        unit_id: None,
        resolve_state: flex_resolve::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        assets: flex_resolve::Assets::default(),
        defs: flex_resolve::Defs {
            list: definitions
                .iter()
                .map(|d| {
                    flex_resolve::Definition::new(
                        flex_ids::QName::parse_any(d),
                        flex_resolve::DefKind::TopLevel,
                        None,
                    )
                })
                .collect(),
            ..flex_resolve::Defs::default()
        },
        deps: flex_resolve::Deps::default(),
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        diags: flex_resolve::Diags::default(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated: flex_resolve::GeneratedArtifact::new(flex_resolve::GeneratedKind::None),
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
