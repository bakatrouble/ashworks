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
        external_classes: std::sync::Arc::default(),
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
        parse_probes: Vec::new(),
        generated_kind: kind,
        file_private_ticket: None,
        file_includes: Vec::new(),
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
            "Main.mxml",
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
    let mut graph = build_graph(&units, &empty_catalog(), &["Main.mxml".into()], 1000);
    let sim = &graph.sim;
    let watcher = graph.app_node_of_unit[1].expect("innocent node");
    let fake = graph.app_node_of_unit[2].expect("fake node");
    assert_eq!(sim.watcher_nodes, vec![watcher], "kind decides watcher");
    let host = graph.app_node_of_unit[0].expect("host node");
    let expr_deps = &sim.nodes[host].deps[3];
    assert!(
        expr_deps.contains(&Dep::Watcher),
        "edge to watcher-kind def is a watcher edge: {expr_deps:?}"
    );
    assert!(
        expr_deps.contains(&Dep::Node(fake)),
        "edge to watcher-named plain unit resolves: {expr_deps:?}"
    );
    // Two-phase run mirroring `mod.rs`: phase-1 host generate
    // fails on the watcher circularity, `unitsReset` resets every
    // not-yet-generated unit, phase-2 generate appends the watcher
    // companion; the fake unit arrives via normal dep appends.
    // Both mint tickets.
    for &root in &graph.roots {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    graph.sim.phase = 2;
    graph.sim.units_reset();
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

/// Library units (SWC scripts, playerglobal) carry typeInfo and
/// never run ASC analysis in Java (`As3Compiler.analyze1` returns
/// at once when `unit.hasTypeInfo`, As3Compiler.java:507-510), so
/// they consume no file-private ticket: an application unit whose
/// inheritance dep resolves to SWC/player wrappers still mints $0,
/// and the wrappers themselves never mint.
#[test]
fn library_wrappers_consume_no_ticket() {
    let mut host = unit("Main.as", GeneratedKind::None, &["Main"], &[]);
    host.add_dependency_kinded("mx.core.Foo".to_string(), "i");
    let units = vec![host];
    let catalog = Catalog {
        swc_scripts: vec![(vec!["mx.core.Foo".to_string()], Vec::new())],
        player_scripts: vec![(vec!["flash.display.Bar".to_string()], Vec::new())],
        player_defs: HashSet::new(),
        components: HashSet::new(),
    };
    let mut graph = build_graph(&units, &catalog, &["Main.as".into()], 1000);
    let host = graph.app_node_of_unit[0].expect("host node");
    // Graph construction order (`graph.rs`): app units, then SWC
    // scripts, then playerglobal scripts — so with one app unit and
    // one script of each kind, the wrappers sit right after the host
    // (the SWC node is also the host's resolved `i` dep target).
    let swc = graph.sim.nodes[host].deps[0]
        .iter()
        .find_map(|dep| match dep {
            Dep::Node(index) => Some(*index),
            Dep::Unresolved | Dep::Player | Dep::Watcher => None,
        })
        .expect("host i-dep resolves to the SWC wrapper");
    let player = swc + 1;
    // Wrappers execute (and would mint) ahead of the gated host.
    graph.sim.append(swc);
    graph.sim.append(player);
    for &root in &graph.roots {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    assert_eq!(
        graph.sim.nodes[host].ticket,
        Some(0),
        "host mints first: library wrappers consume no ticket"
    );
    assert_eq!(
        graph.sim.nodes[swc].ticket, None,
        "SWC wrapper never mints (hasTypeInfo analyze1 early-return)"
    );
    assert_eq!(
        graph.sim.nodes[player].ticket, None,
        "playerglobal wrapper never mints"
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
    let graph = build_graph(&units, &empty_catalog(), &[], 1000);
    assert_eq!(
        graph.app_node_of_unit[0], None,
        "kind-carrying stamp skipped"
    );
    assert!(
        graph.app_node_of_unit[1].is_some(),
        "name alone never skips a plain unit"
    );
}

/// The three generated-unit append sets of the ticket simulation come
/// from the creation-site [`GeneratedKind`], never from a source-name
/// suffix. Java stamps that identity where it builds each `Source`:
/// `_X_Styles` (`StylesContainer.java:693-696`), `_X_FlexInit`
/// (`PreLink.java:1064-1074`), the SystemManager/FlexModuleFactory
/// subclass (`PreLink.java:1236-1244`), `_CompiledResourceBundleInfo`
/// (`PreLink.java:2655-2665`) and the CSS embed carrier
/// (`EmbedEvaluator.java:430-437`). The segments themselves run in
/// `PreLink.java:136-147` (Styles first, then FlexInit, then the loader,
/// then bundle-info).
///
/// Half the units below carry a generated-looking name but no kind;
/// the other half carry a kind under an innocuous name. Before the
/// fix the name half is classified and the kind half is not.
#[test]
fn generated_append_sets_are_kind_not_name() {
    let units = vec![
        // Creation-site kinds under innocuous names.
        unit(
            "plain_styles.as",
            GeneratedKind::Styles,
            &["PlainStyles"],
            &[],
        ),
        unit(
            "plain_init.as",
            GeneratedKind::FlexInit,
            &["PlainInit"],
            &[],
        ),
        unit(
            "plain_loader.as",
            GeneratedKind::SystemManagerLoader,
            &["PlainLoader"],
            &[],
        ),
        unit(
            "plain_factory.as",
            GeneratedKind::ModuleFactoryLoader,
            &["PlainFactory"],
            &[],
        ),
        unit(
            "plain_bundle.as",
            GeneratedKind::BundleInfo,
            &["PlainBundle"],
            &[],
        ),
        unit(
            "plain_embed.as",
            GeneratedKind::CssEmbedAsset,
            &["PlainEmbed"],
            &[],
        ),
        // Plain units wearing the old name patterns.
        unit("_Fake_Styles.as", GeneratedKind::None, &["FakeStyles"], &[]),
        unit(
            "_Fake_FlexInit-generated.as",
            GeneratedKind::None,
            &["FakeInit"],
            &[],
        ),
        unit(
            "_Fake_mx_managers_SystemManager.as",
            GeneratedKind::None,
            &["FakeLoader"],
            &[],
        ),
        unit(
            "_Fake_mx_core_FlexModuleFactory.as",
            GeneratedKind::None,
            &["FakeFactory"],
            &[],
        ),
        unit(
            "_CompiledResourceBundleInfo-generated.as",
            GeneratedKind::None,
            &["FakeBundle"],
            &[],
        ),
        unit(
            "_class_embed_css_Fake.as",
            GeneratedKind::None,
            &["FakeEmbed"],
            &[],
        ),
    ];
    let graph = build_graph(&units, &empty_catalog(), &[], 1000);
    let at = |index: usize| graph.app_node_of_unit[index].expect("app node");

    assert_eq!(graph.extra, vec![at(0)], "Styles kind, not _Styles.as name");
    assert_eq!(
        graph.postrun,
        vec![at(1), at(2), at(3), at(4)],
        "FlexInit -> loader -> bundle order by kind"
    );
    assert_eq!(
        graph.sim.embed_nodes,
        vec![at(5)],
        "CSS embed kind, not _class_embed_ name"
    );
    let generated: Vec<usize> = graph
        .extra
        .iter()
        .chain(graph.postrun.iter())
        .chain(graph.sim.embed_nodes.iter())
        .copied()
        .collect();
    for (index, plain) in units.iter().enumerate().skip(6) {
        assert!(
            !generated.contains(&at(index)),
            "{} must stay an ordinary unit: its name is not a kind",
            plain.source_name
        );
    }
}

/// Deferred library units mint in iteration 2 ahead of the watcher
/// (Java `batch`/`unitsReset` rule, synthetic numbers only): the
/// host's first `generate` fails on the watcher circularity, so
/// `reuse`+`unitsReset` (CompilerAPI.java:1298,1758) reset it; the
/// deferred SWC units, first compiled in iteration 2 with cached
/// typeInfo cleared (`removeTypeInfo`, CompilationUnit.java:
/// 379-397), run FlowAnalyzer at `analyze1` (AbcCompiler.java:
/// 288-318) and mint $1-$4 after the host's $0, so the watcher
/// companion appended at the second generate mints $5 — not $1.
#[test]
fn deferred_library_units_mint_before_watcher() {
    let mut host = unit(
        "Main.mxml",
        GeneratedKind::None,
        &["Main"],
        &["_MainWatcherSetupUtil"],
    );
    for def in ["lib.Dep0", "lib.Dep1", "lib.Dep2", "IWatcherSetupUtil2"] {
        host.add_dependency_kinded(def.to_string(), "e");
    }
    let mut watcher = unit(
        "_MainWatcherSetupUtil.as",
        GeneratedKind::WatcherSetup,
        &["_MainWatcherSetupUtil"],
        &[],
    );
    watcher.add_dependency_kinded("IWatcherSetupUtil2".to_string(), "i");
    let units = vec![host, watcher];
    let catalog = Catalog {
        swc_scripts: ["lib.Dep0", "lib.Dep1", "lib.Dep2", "IWatcherSetupUtil2"]
            .iter()
            .map(|def| (vec![(*def).to_string()], Vec::new()))
            .collect(),
        player_scripts: Vec::new(),
        player_defs: HashSet::new(),
        components: HashSet::new(),
    };
    let mut graph = build_graph(&units, &catalog, &["Main.mxml".into()], 1000);
    for &root in &graph.roots {
        graph.sim.append(root);
    }
    graph.sim.batch2();
    graph.sim.phase = 2;
    graph.sim.units_reset();
    graph.sim.batch2();

    let host_node = graph.app_node_of_unit[0].expect("host node");
    let watcher_node = graph.app_node_of_unit[1].expect("watcher node");
    assert_eq!(graph.sim.nodes[host_node].ticket, Some(0), "host first");
    let mut lib_tickets: Vec<u32> = graph.sim.nodes[host_node].deps[3]
        .iter()
        .filter_map(|dep| match dep {
            Dep::Node(index) => graph.sim.nodes[*index].ticket,
            Dep::Unresolved | Dep::Player | Dep::Watcher => None,
        })
        .collect();
    lib_tickets.sort_unstable();
    assert_eq!(
        lib_tickets,
        vec![1, 2, 3, 4],
        "four deferred library units mint ahead of the watcher"
    );
    assert_eq!(
        graph.sim.nodes[watcher_node].ticket,
        Some(5),
        "watcher mints after host + deferred library units"
    );
}
