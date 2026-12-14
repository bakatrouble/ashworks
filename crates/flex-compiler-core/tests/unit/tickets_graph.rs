//! Graph-construction identity tests (see `graph::tests`).

use flex_compiler_core::prelink::tickets::graph::{Catalog, build_graph};
use flex_compiler_core::prelink::tickets::sim::Dep;
use flex_compiler_core::{
    CompilationUnit, CompilerContext, GeneratedKind, UnitResolveState, Workflow,
};
use std::collections::HashSet;

fn unit(
    name: &str,
    kind: GeneratedKind,
    defined: &[&str],
    dependencies: &[&str],
) -> CompilationUnit {
    let mut unit = CompilationUnit {
        source_name: name.into(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: defined.iter().map(|def| (*def).to_string()).collect(),
        defined_classes: Vec::new(),
        referenced_names: std::collections::HashSet::new(),
        placeholders: Vec::new(),
        interface_first_dep: false,
        implements_interfaces: Vec::new(),
        implements_entry_ordinal: 0,
        class_census: Vec::new(),
        external_classes: abc::emitter::ExternalClasses::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diagnostics: Vec::new(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        generated_kind: kind,
        file_private_ticket: None,
        resolve_state: UnitResolveState::default(),
    };
    for dep in dependencies {
        unit.add_dependency_kinded((*dep).to_string(), "e");
    }
    unit
}

fn empty_catalog() -> Catalog {
    Catalog {
        swc_scripts: Vec::new(),
        player_scripts: Vec::new(),
        player_defs: HashSet::new(),
        components: HashSet::new(),
    }
}

/// Watcher identity comes from the generation-event kind
/// (`DataBindingExtension.java:153-160`), never the file name:
/// a watcher-kind unit under an innocuous name is the watcher
/// companion (dep edges unresolved, host-generate appends it),
/// while a watcher-named unit without the kind is an ordinary
/// unit (dep edges resolve, dep appends mint its ticket).
#[test]
fn watcher_identity_is_kind_not_name() {
    let units = vec![
        unit(
            "Main.as",
            GeneratedKind::None,
            &["Main"],
            &["_MainWatcherSetupUtil", "_FakeWatcherSetupUtil"],
        ),
        unit(
            "innocent.as",
            GeneratedKind::WatcherSetup,
            &["_MainWatcherSetupUtil"],
            &[],
        ),
        unit(
            "_FakeWatcherSetupUtil.as",
            GeneratedKind::None,
            &["_FakeWatcherSetupUtil"],
            &[],
        ),
    ];
    let mut graph = build_graph(&units, &empty_catalog(), &["Main.as".into()]);
    let sim = &graph.sim;
    let watcher = graph.app_node_of_unit[1].expect("innocent node");
    let fake = graph.app_node_of_unit[2].expect("fake node");
    assert_eq!(sim.watcher_nodes, vec![watcher], "kind decides watcher");
    let host = graph.app_node_of_unit[0].expect("host node");
    let expr_deps = &sim.nodes[host].deps[3];
    assert!(
        expr_deps.contains(&Dep::Unresolved),
        "edge to watcher-kind def stays unresolved: {expr_deps:?}"
    );
    assert!(
        expr_deps.contains(&Dep::Node(fake)),
        "edge to watcher-named plain unit resolves: {expr_deps:?}"
    );
    // Two-phase run mirroring `mod.rs`: phase-1 host generate
    // fails on the watcher circularity, hosts reset, phase-2
    // generate appends the watcher companion; the fake unit
    // arrives via normal dep appends. Both mint tickets.
    for &root in &graph.roots {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    graph.sim.phase = 2;
    graph.sim.counter = 0;
    for &node in &graph.sim.sources.clone() {
        if !graph.sim.nodes[node].internal {
            graph.sim.nodes[node].check_mask = 0;
            graph.sim.nodes[node].deep_mask = 0;
        }
    }
    let host = graph.app_node_of_unit[0].expect("host node");
    let nd = &mut graph.sim.nodes[host];
    nd.stage = 0;
    nd.typeinfo = false;
    nd.ticket = None;
    nd.check_mask = 0;
    nd.deep_mask = 0;
    graph.sim.batch2();
    assert!(
        graph.sim.nodes[watcher].ticket.is_some(),
        "watcher-kind companion minted via generate hook"
    );
    assert!(
        graph.sim.nodes[fake].ticket.is_some(),
        "watcher-named plain unit minted via dep append"
    );
}

/// The version-stamp pseudo-unit is skipped by its creation-site
/// kind (`GeneratedKind::FrameworkVersion`), not its name: a
/// kind-carrying unit under a plain name gets no graph node,
/// while a plain unit that happens to carry the stamp name does.
#[test]
fn framework_stamp_skip_is_kind_not_name() {
    let units = vec![
        unit(
            "plain.as",
            GeneratedKind::FrameworkVersion,
            &["_FrameworkVersion"],
            &[],
        ),
        unit(
            "_framework_version",
            GeneratedKind::None,
            &["_FrameworkVersion"],
            &[],
        ),
    ];
    let graph = build_graph(&units, &empty_catalog(), &[]);
    assert_eq!(
        graph.app_node_of_unit[0], None,
        "kind-carrying stamp skipped"
    );
    assert!(
        graph.app_node_of_unit[1].is_some(),
        "name alone never skips a plain unit"
    );
}
