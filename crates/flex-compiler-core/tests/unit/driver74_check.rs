//! FLEX-74 residue slice 5: `check`/`checkInheritance`/`checkDeep`
//! gates (`CompilerAPI.java:1136,1183,1233`) consult the loaded
//! sim universe — unresolved edges fail against a loaded catalog
//! and pass as external-known or in hermetic empty-universe mode.

use std::collections::HashSet;

use flex_compiler_core::prelink::tickets::graph::{Catalog, build_graph};
use flex_compiler_core::{
    CompilationUnit, CompilerContext, GeneratedKind, UnitResolveState, Workflow,
};

fn sim_unit(name: &str, defined: &[&str], deps: &[(&str, &str)]) -> CompilationUnit {
    let mut unit = CompilationUnit {
        source_name: name.into(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: defined.iter().map(|d| (*d).to_string()).collect(),
        defined_classes: Vec::new(),
        referenced_names: HashSet::new(),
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
    for (dep, kinds) in deps {
        unit.add_dependency_kinded((*dep).to_string(), kinds);
    }
    unit
}

fn loaded_catalog() -> Catalog {
    Catalog::from_scripts(
        vec![(vec!["Lib".to_string()], Vec::new())],
        Vec::new(),
        HashSet::new(),
        HashSet::new(),
    )
}

fn run(units: &[CompilationUnit], catalog: &Catalog, known: &HashSet<String>) -> (Option<u32>, u8) {
    let names: Vec<String> = units.iter().map(|u| u.source_name.clone()).collect();
    let mut graph = build_graph(units, catalog, &names, 1000, &[], known);
    for &root in &graph.roots.clone() {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    let host = graph.app_node_of_unit[0].expect("host node");
    (graph.sim.nodes[host].ticket, graph.sim.nodes[host].stage)
}

/// Against a loaded SWC universe, a genuinely missing inheritance
/// dep fails `check` (`CompilerAPI.java:1136`): the host stalls
/// before parse2 and never mints.
#[test]
fn loaded_universe_missing_inheritance_fails_check() {
    let units = vec![sim_unit("Main.as", &["Main"], &[("Missing", "i")])];
    let (ticket, _) = run(&units, &loaded_catalog(), &HashSet::new());
    assert_eq!(ticket, None, "unresolved inheritance dep must fail check");
}

/// The same name known to the driver universe (symbol table /
/// source-path pullable) wires external and passes, as Java's
/// `findSourceByQName` hit does.
#[test]
fn loaded_universe_external_known_passes_check() {
    let units = vec![sim_unit("Main.as", &["Main"], &[("Missing", "i")])];
    let known: HashSet<String> = ["Missing".to_string()].into_iter().collect();
    let (ticket, _) = run(&units, &loaded_catalog(), &known);
    assert_ne!(ticket, None, "external-known dep must pass check");
}

/// `checkDeep` (`CompilerAPI.java:1233`): a missing name deep in
/// the types chain stalls the host before analyze4; marking it
/// external-known lets the host complete.
#[test]
fn loaded_universe_missing_deep_dep_stalls_host() {
    let units = vec![
        sim_unit("Main.as", &["Main"], &[("Helper", "s")]),
        sim_unit("Helper.as", &["Helper"], &[("Missing", "i")]),
    ];
    let a4 = 7_u8;
    let (_, stage) = run(&units, &loaded_catalog(), &HashSet::new());
    assert!(stage < a4, "host stalls before analyze4, stage={stage}");
    let known: HashSet<String> = ["Missing".to_string()].into_iter().collect();
    let (ticket, stage) = run(&units, &loaded_catalog(), &known);
    assert!(
        ticket.is_some() && stage >= a4,
        "external-known completes: stage={stage}"
    );
}

/// A player-only catalog also counts as a loaded universe.
#[test]
fn player_only_catalog_counts_as_loaded_universe() {
    let catalog = Catalog::from_scripts(
        Vec::new(),
        vec![(vec!["flash.display.Sprite".to_string()], Vec::new())],
        HashSet::from(["flash.display.Sprite".to_string()]),
        HashSet::new(),
    );
    let units = vec![sim_unit("Main.as", &["Main"], &[("Missing", "i")])];
    let (ticket, _) = run(&units, &catalog, &HashSet::new());
    assert_eq!(ticket, None, "player-loaded universe must fail missing dep");
}
