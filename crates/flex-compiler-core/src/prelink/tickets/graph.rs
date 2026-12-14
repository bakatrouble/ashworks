//! Simulation graph construction: driver-snapshot application
//! units, SWC wrapper scripts, and playerglobal scripts from the
//! wave catalog (`super::super::wave_graph::catalog_scripts`), plus
//! the first-iteration deferred set (units Java appends only in the
//! second B1 iteration, after the host-generate circularity reset).

use std::collections::{HashMap, HashSet};

use super::super::wave_graph::catalog_scripts;
use super::sim::{Dep, NodeKind, TicketNode, TicketSim, has_ext};
use crate::{CompilationUnit, GeneratedKind};

fn dotted(name: &str) -> String {
    name.replace(':', ".")
}

/// One catalog script as `(defs, (dep id, kind code) edges)`.
type ScriptData = (Vec<String>, Vec<(String, String)>);

/// Catalog half of the graph (scripts, player defs, component
/// class names), loaded once and cached by the caller.
#[derive(Debug)]
pub(super) struct Catalog {
    pub(super) swc_scripts: Vec<ScriptData>,
    pub(super) player_scripts: Vec<ScriptData>,
    pub(super) player_defs: HashSet<String>,
    pub(super) components: HashSet<String>,
}

impl Catalog {
    pub(super) fn load(swc: &crate::resolve::SwcLibpath) -> Self {
        let (scripts, player_defs, player_scripts, components) = catalog_scripts(swc);
        let convert = |scripts: Vec<super::super::wave_graph::ScriptInfo>| {
            scripts
                .into_iter()
                .map(|script| {
                    let deps = script
                        .deps
                        .into_iter()
                        .map(|(id, dep_type)| {
                            let kind = dep_type
                                .as_deref()
                                .and_then(|t| t.chars().next())
                                .map_or_else(String::new, |c| c.to_string());
                            (id, kind)
                        })
                        .collect();
                    (script.defs, deps)
                })
                .collect()
        };
        Catalog {
            swc_scripts: convert(scripts),
            player_scripts: convert(player_scripts),
            player_defs,
            components,
        }
    }
}

/// Playerglobal builtin roots appended before B1
/// (`getCommonBuiltinClasses` seeds in Java).
const BUILTINS: &[&str] = &[
    "Object",
    "Class",
    "Function",
    "Boolean",
    "Number",
    "String",
    "Array",
    "int",
    "uint",
    "Namespace",
    "RegExp",
    "XML",
    "XMLList",
];

fn app_kind(name: &str) -> NodeKind {
    if has_ext(name, "properties") {
        NodeKind::Props
    } else if has_ext(name, "css") {
        NodeKind::Css
    } else {
        NodeKind::As
    }
}

fn slot_of(cat: char) -> Option<usize> {
    match cat {
        'i' => Some(0),
        'n' => Some(1),
        's' => Some(2),
        'e' => Some(3),
        _ => None,
    }
}

/// A built simulation graph plus its phase seed lists.
#[derive(Debug)]
pub(super) struct Graph {
    pub(super) sim: TicketSim,
    pub(super) roots: Vec<usize>,
    pub(super) extra: Vec<usize>,
    pub(super) postrun: Vec<usize>,
    pub(super) builtin_nodes: Vec<usize>,
    pub(super) app_node_of_unit: Vec<Option<usize>>,
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single graph-assembly pass mirroring the offline simulator setup; splitting would scatter the resolver/wiring state"
)]
pub(super) fn build_graph(
    units: &[CompilationUnit],
    catalog: &Catalog,
    initial_sources: &[String],
) -> Graph {
    let mut nodes: Vec<TicketNode> = Vec::new();
    let mut app_node_of_unit: Vec<Option<usize>> = Vec::with_capacity(units.len());
    let mut app_by_name: HashMap<String, usize> = HashMap::new();
    for unit in units {
        if unit.generated_kind == GeneratedKind::FrameworkVersion {
            app_node_of_unit.push(None);
            continue;
        }
        let raw_deps: Vec<(String, String)> = unit
            .dependencies
            .iter()
            .enumerate()
            .map(|(index, dep)| {
                let kinds = unit
                    .dependency_kinds
                    .get(index)
                    .map_or("", String::as_str)
                    .to_string();
                (dep.clone(), kinds)
            })
            .collect();
        let defs: Vec<String> = unit.definitions.iter().map(|def| dotted(def)).collect();
        let index = nodes.len();
        app_by_name.insert(unit.source_name.clone(), index);
        app_node_of_unit.push(Some(index));
        nodes.push(TicketNode::new(
            unit.source_name.clone(),
            app_kind(&unit.source_name),
            defs,
            raw_deps,
            false,
            1000,
            unit.generated_kind == GeneratedKind::WatcherSetup,
        ));
    }
    let app_count = nodes.len();
    for (defs, deps) in &catalog.swc_scripts {
        let name = format!("swc:{}", defs.first().map_or("?", String::as_str));
        nodes.push(TicketNode::new(
            name,
            NodeKind::Swc,
            defs.clone(),
            deps.clone(),
            false,
            0,
            false,
        ));
    }
    let player_start = nodes.len();
    for (defs, deps) in &catalog.player_scripts {
        let name = format!("player:{}", defs.first().map_or("?", String::as_str));
        nodes.push(TicketNode::new(
            name,
            NodeKind::Player,
            defs.clone(),
            deps.clone(),
            true,
            0,
            false,
        ));
    }
    // Resolver: app defs first, then SWC, then player (first wins).
    let mut resolver: HashMap<String, Dep> = HashMap::new();
    for (index, node) in nodes.iter().enumerate() {
        for def in &node.defs {
            resolver.entry(def.clone()).or_insert(Dep::Node(index));
        }
    }
    // Watcher-companion definitions (kind-carrying app units only):
    // edges to them stay unresolved in the dep pools; the host
    // `generate` hook appends them (`DataBindingExtension.java:153-160`
    // adds the companion as a generated source, not a dep edge).
    let watcher_defs: HashSet<String> = nodes[..app_count]
        .iter()
        .filter(|node| node.watcher)
        .flat_map(|node| node.defs.iter().cloned())
        .collect();
    let resolve_in = |resolver: &HashMap<String, Dep>, name: &str| -> Dep {
        let key = dotted(name);
        if watcher_defs.contains(&key) {
            return Dep::Unresolved;
        }
        if let Some(dep) = resolver.get(&key) {
            return *dep;
        }
        if catalog.player_defs.contains(&key) {
            return Dep::Player;
        }
        Dep::Unresolved
    };
    // Wire dependency edges per category (deduped by target).
    for node in &mut nodes {
        let raw_deps = node.raw_deps.clone();
        for (dep_name, kinds) in &raw_deps {
            let target = resolve_in(&resolver, dep_name);
            for cat in kinds.chars() {
                if let Some(slot) = slot_of(cat)
                    && !node.deps[slot].contains(&target)
                {
                    node.deps[slot].push(target);
                }
            }
        }
    }
    // Binding pseudo-units appended at MXML host parse2 (validated
    // offline: they mint in the segment that first runs them).
    let mut pseudo_nodes = Vec::new();
    for i in 0..2 {
        pseudo_nodes.push(nodes.len());
        nodes.push(TicketNode::new(
            format!("pseudo-binding{i}"),
            NodeKind::As,
            Vec::new(),
            Vec::new(),
            false,
            0,
            false,
        ));
    }

    let watcher_nodes: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].watcher)
        .collect();
    let embed_nodes: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].name.contains("_class_embed_"))
        .collect();
    let bundle_nodes: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].kind == NodeKind::Props)
        .collect();

    let mut roots: Vec<usize> = initial_sources
        .iter()
        .filter_map(|name| app_by_name.get(name).copied())
        .collect();
    if roots.is_empty() && app_count > 0 {
        roots.push(0);
    }

    let mut player_by_def: HashMap<String, usize> = HashMap::new();
    for (index, node) in nodes.iter().enumerate().skip(player_start) {
        for def in &node.defs {
            player_by_def.entry(def.clone()).or_insert(index);
        }
    }
    let builtin_nodes: Vec<usize> = BUILTINS
        .iter()
        .filter_map(|name| player_by_def.get(*name).copied())
        .collect();

    let extra: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].name.ends_with("_Styles.as"))
        .collect();
    let mut postrun: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].name.ends_with("_FlexInit-generated.as"))
        .collect();
    postrun.extend((0..app_count).filter(|&i| {
        nodes[i].name.contains("_mx_managers_SystemManager")
            || nodes[i].name.contains("_mx_core_FlexModuleFactory")
    }));
    postrun.extend(
        (0..app_count).filter(|&i| nodes[i].name == "_CompiledResourceBundleInfo-generated.as"),
    );

    // Closure defs reachable from the roots (bundle append gate).
    let mut closure_defs: HashSet<String> = HashSet::new();
    let mut seen: HashSet<usize> = HashSet::new();
    let mut stack = roots.clone();
    while let Some(node) = stack.pop() {
        if !seen.insert(node) {
            continue;
        }
        closure_defs.extend(nodes[node].defs.iter().cloned());
        for slot_deps in &nodes[node].deps {
            for dep in slot_deps {
                if let Dep::Node(target) = dep {
                    stack.push(*target);
                }
            }
        }
    }

    let (deferred, hosts_with_watcher) = super::deferred::compute_deferred(
        &nodes,
        &resolver,
        catalog,
        units,
        &app_node_of_unit,
        &roots,
        &builtin_nodes,
        &extra,
        &postrun,
        &watcher_nodes,
    );

    Graph {
        sim: TicketSim {
            nodes,
            sources: Vec::new(),
            counter: 0,
            phase: 1,
            deferred,
            hosts_with_watcher,
            watcher_nodes,
            embed_nodes,
            bundle_nodes,
            pseudo_nodes,
            closure_defs,
        },
        roots,
        extra,
        postrun,
        builtin_nodes,
        app_node_of_unit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Workflow;

    fn unit(name: &str, kind: GeneratedKind, defs: &[&str], deps: &[&str]) -> CompilationUnit {
        let mut unit = CompilationUnit {
            source_name: name.into(),
            workflow: Workflow::default(),
            context: Default::default(),
            bytes: None,
            definitions: defs.iter().map(|def| (*def).to_string()).collect(),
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
        };
        for dep in deps {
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
        assert_eq!(graph.app_node_of_unit[0], None, "kind-carrying stamp skipped");
        assert!(
            graph.app_node_of_unit[1].is_some(),
            "name alone never skips a plain unit"
        );
    }
}
