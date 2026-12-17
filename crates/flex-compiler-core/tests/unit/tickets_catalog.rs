//! Slice 33: shared catalog templates must not leak state
//! between the 32 per-snapshot ticket-graph rebuilds.

use flex_compiler_core::prelink::tickets::graph::{Catalog, build_graph};
use flex_compiler_core::prelink::tickets::sim::Dep;
use flex_compiler_core::{
    CompilationUnit, CompilerContext, GeneratedKind, UnitResolveState, Workflow,
};
use std::collections::HashSet;

fn unit(name: &str, defined: &[&str], dependencies: &[&str]) -> CompilationUnit {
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
        external_classes: std::sync::Arc::default(),
        dependencies: Vec::new(),
        dependency_kinds: Vec::new(),
        generated_text: None,
        diagnostics: Vec::new(),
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
        generated_kind: GeneratedKind::None,
        file_private_ticket: None,
        file_includes: Vec::new(),
        resolve_state: UnitResolveState::default(),
    };
    for dep in dependencies {
        unit.add_dependency_kinded((*dep).to_string(), "e");
    }
    unit
}

/// Slice 33: the catalog half is cached once as immutable
/// `TicketNode` templates and shared (Arc defs/raw deps) across
/// all 32 distinct ticket snapshots. Reusing the same catalog
/// instance must not leak state between rebuilds: an identical
/// snapshot reproduces the same resolved edges and tickets even
/// after a different snapshot interleaves, while a changed app
/// dep must still change per-build resolution (app defs shadow
/// and watcher sets are recomputed each build).
fn run_tickets(
    units: &[CompilationUnit],
    catalog: &Catalog,
    initial: &[String],
) -> (std::sync::Arc<[Vec<Dep>; 4]>, Vec<Option<u32>>) {
    let mut graph = build_graph(units, catalog, initial, 1000, &[], &HashSet::new());
    let deps = graph.sim.nodes[0].deps.clone();
    let sim = &mut graph.sim;
    for &root in &graph.roots {
        sim.append(root);
    }
    sim.phase = 1;
    sim.batch2();
    sim.phase = 2;
    sim.units_reset();
    sim.batch2();
    sim.counter = 0;
    for &extra in &graph.extra.clone() {
        sim.append(extra);
    }
    sim.batch2();
    sim.counter = 0;
    for &post in &graph.postrun.clone() {
        sim.append(post);
    }
    sim.counter = 0;
    sim.batch2();
    let tickets = graph
        .app_node_of_unit
        .iter()
        .map(|node| node.and_then(|n| graph.sim.nodes[n].ticket))
        .collect();
    (deps, tickets)
}

#[test]
fn shared_catalog_templates_do_not_leak_between_snapshots() {
    let catalog = Catalog::from_scripts(
        vec![
            (vec!["lib.Dep0".to_string()], Vec::new()),
            (
                vec!["lib.Dep1".to_string()],
                vec![("lib.Dep0".to_string(), "i".to_string())],
            ),
        ],
        vec![(vec!["flash.display.Bar".to_string()], Vec::new())],
        HashSet::new(),
        HashSet::new(),
    );
    let initial = vec!["A.as".to_string(), "B.as".to_string()];
    let snap_a = vec![
        unit("A.as", &["A"], &["lib.Dep0"]),
        unit("B.as", &["B"], &["lib.Dep1"]),
    ];
    let snap_b = vec![
        unit("A.as", &["A"], &["lib.Dep1"]),
        unit("B.as", &["B"], &[]),
    ];
    let (deps_a, tickets_a) = run_tickets(&snap_a, &catalog, &initial);
    let (deps_b, _tickets_b) = run_tickets(&snap_b, &catalog, &initial);
    let (deps_a2, tickets_a2) = run_tickets(&snap_a, &catalog, &initial);
    assert_eq!(
        deps_a, deps_a2,
        "shared catalog must give identical edges for an identical snapshot"
    );
    assert_eq!(
        tickets_a, tickets_a2,
        "shared catalog must give identical tickets for an identical snapshot"
    );
    assert_ne!(
        deps_a, deps_b,
        "app dep changes must still resolve per build under shared templates"
    );
}

/// Slice 34: a pre-wired catalog node is reused only while its raw
/// dep targets are unaffected by app definitions. When an app unit
/// defines the same name, that node must be rewired to the app node
/// (and the offset applied to the other catalog nodes must keep
/// their wiring exact).
#[test]
fn app_def_shadow_rewires_prewired_catalog_node() {
    let catalog = Catalog::from_scripts(
        vec![
            (vec!["lib.Dep0".to_string()], Vec::new()),
            (
                vec!["lib.Consumer".to_string()],
                vec![("lib.Dep0".to_string(), "i".to_string())],
            ),
        ],
        Vec::new(),
        HashSet::new(),
        HashSet::new(),
    );
    let initial = vec!["Main.as".to_string()];
    // Node order: app Main = 0, catalog lib.Dep0 = 1, lib.Consumer = 2.
    let plain = vec![unit("Main.as", &["Main"], &[])];
    let g_plain = build_graph(&plain, &catalog, &initial, 1000, &[], &HashSet::new());
    assert_eq!(
        g_plain.sim.nodes[2].deps[0].as_slice(),
        &[Dep::Node(1)],
        "unshadowed catalog dep keeps its pre-wired, offset target"
    );

    let shadow = vec![unit("Main.as", &["lib.Dep0"], &[])];
    let g_shadow = build_graph(&shadow, &catalog, &initial, 1000, &[], &HashSet::new());
    assert_eq!(
        g_shadow.sim.nodes[2].deps[0].as_slice(),
        &[Dep::Node(0)],
        "app def shadows the catalog dep and must rewire that node"
    );

    let g_again = build_graph(&plain, &catalog, &initial, 1000, &[], &HashSet::new());
    assert_eq!(
        g_again.sim.nodes[2].deps[0].as_slice(),
        &[Dep::Node(1)],
        "reuse restored for the unshadowed snapshot"
    );
}
