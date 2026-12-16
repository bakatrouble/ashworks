//! Simulation graph construction: driver-snapshot application
//! units, SWC wrapper scripts, and playerglobal scripts from the
//! wave catalog (`super::super::wave_graph::catalog_scripts`), plus
//! the first-iteration deferred set (units Java appends only in the
//! second B1 iteration, after the host-generate circularity reset).

use std::collections::{HashMap, HashSet};

use super::sim::{Dep, NodeKind, TicketNode, TicketSim, has_ext};
use crate::{CompilationUnit, GeneratedKind};

fn dotted(name: &str) -> String {
    name.replace(':', ".")
}

fn dotted_cow(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains(':') {
        std::borrow::Cow::Owned(name.replace(':', "."))
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

pub use super::catalog::Catalog;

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
pub struct Graph {
    pub sim: TicketSim,
    pub roots: Vec<usize>,
    /// Styles nodes appended in the PreLink segment (creation-site
    /// `GeneratedKind::Styles`, `StylesContainer.java:696`).
    pub extra: Vec<usize>,
    /// FlexInit, loader and bundle-info nodes appended in the postRun
    /// segment (`PreLink.java:137-147`).
    pub postrun: Vec<usize>,
    pub(super) builtin_nodes: Vec<usize>,
    pub app_node_of_unit: Vec<Option<usize>>,
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single graph-assembly pass mirroring the offline simulator setup; splitting would scatter the resolver/wiring state"
)]
#[allow(
    clippy::cast_precision_loss,
    reason = "Java calculateBudget divides a long file size in double arithmetic"
)]
#[must_use]
pub fn build_graph(
    units: &[CompilationUnit],
    catalog: &Catalog,
    initial_sources: &[String],
    factor: u32,
) -> Graph {
    let mut nodes: Vec<TicketNode> = Vec::new();
    let mut app_node_of_unit: Vec<Option<usize>> = Vec::with_capacity(units.len());
    let mut app_by_name: HashMap<String, usize> = HashMap::new();
    // Dotted app defs live outside the node vector so the resolver
    // can borrow them while nodes are mutated during wiring.
    let mut app_defs_dotted: Vec<Vec<String>> = Vec::with_capacity(units.len());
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
        app_defs_dotted.push(defs.clone());
        let index = nodes.len();
        app_by_name.insert(unit.source_name.clone(), index);
        app_node_of_unit.push(Some(index));
        nodes.push(TicketNode::new(
            unit.source_name.clone(),
            app_kind(&unit.source_name),
            unit.generated_kind,
            defs,
            raw_deps,
            false,
            // Constant stand-in size: Java charges `s.size() / factor`
            // (`CompilerAPI.java:1050-1062`, `Source.java:380-383`)
            // against the real backing-file size. The simulation
            // snapshot carries no `Source` sizes; see
            // `docs/workflow/driver-f74-residue.md` for the blocker.
            1000,
        ));
    }
    let app_count = nodes.len();
    for template in &catalog.swc_templates {
        nodes.push(template.clone());
    }
    let player_start = nodes.len();
    for template in &catalog.player_templates {
        nodes.push(template.clone());
    }
    // Resolver: app defs first, then SWC, then player (first wins).
    // Slice 33: keys borrow from the immutable app-def/catalog
    // template strings instead of cloning every def per rebuild.
    let mut resolver: HashMap<&str, Dep> = HashMap::new();
    for (index, defs) in app_defs_dotted.iter().enumerate() {
        for def in defs {
            resolver.entry(def.as_str()).or_insert(Dep::Node(index));
        }
    }
    let mut index = app_count;
    for template in &catalog.swc_templates {
        for def in template.defs.iter() {
            resolver.entry(def.as_str()).or_insert(Dep::Node(index));
        }
        index += 1;
    }
    for template in &catalog.player_templates {
        for def in template.defs.iter() {
            resolver.entry(def.as_str()).or_insert(Dep::Node(index));
        }
        index += 1;
    }
    // Watcher-companion definitions (kind-carrying app units only):
    // edges to them stay unresolved in the dep pools; the host
    // `generate` hook appends them (`DataBindingExtension.java:153-160`
    // adds the companion as a generated source, not a dep edge).
    let watcher_defs: HashSet<&str> = (0..app_count)
        .filter(|&i| nodes[i].is_watcher())
        .flat_map(|i| app_defs_dotted[i].iter().map(String::as_str))
        .collect();
    let resolve_in = |resolver: &HashMap<&str, Dep>, name: &str| -> Dep {
        let key = dotted_cow(name);
        if watcher_defs.contains(key.as_ref()) {
            return Dep::Watcher;
        }
        if let Some(dep) = resolver.get(key.as_ref()) {
            return *dep;
        }
        if catalog.player_defs.contains(key.as_ref()) {
            return Dep::Player;
        }
        Dep::Unresolved
    };
    // Wire dependency edges per category (deduped by target).
    // Slice 32: resolve each raw dependency name once per graph
    // build (exact string key, cached Dep) instead of re-dotting
    // and re-looking up per occurrence, and iterate raw_deps in
    // place (no per-node clone).
    let mut resolution_cache: HashMap<String, Dep> = HashMap::new();
    for node in &mut nodes {
        let TicketNode { raw_deps, deps, .. } = node;
        for (dep_name, kinds) in raw_deps.iter() {
            let target = if let Some(&target) = resolution_cache.get(dep_name.as_str()) {
                target
            } else {
                let target = resolve_in(&resolver, dep_name);
                resolution_cache.insert(dep_name.clone(), target);
                target
            };
            for cat in kinds.chars() {
                if let Some(slot) = slot_of(cat)
                    && !deps[slot].contains(&target)
                {
                    deps[slot].push(target);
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
            GeneratedKind::None,
            Vec::new(),
            Vec::new(),
            false,
            0,
        ));
    }

    let watcher_nodes: Vec<usize> = (0..app_count).filter(|&i| nodes[i].is_watcher()).collect();
    // CSS embed carriers are identified by their creation-site kind
    // (`EmbedEvaluator.java:430-437`), not by a `_class_embed_` name:
    // the carrier class name is a codegen detail of `_embed_css_` vars.
    let embed_nodes: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].generated_kind == GeneratedKind::CssEmbedAsset)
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

    let mut player_by_def: HashMap<&str, usize> = HashMap::new();
    for (index, node) in nodes.iter().enumerate().skip(player_start) {
        for def in node.defs.iter() {
            player_by_def.entry(def.as_str()).or_insert(index);
        }
    }
    let builtin_nodes: Vec<usize> = BUILTINS
        .iter()
        .filter_map(|name| player_by_def.get(*name).copied())
        .collect();

    // Append segments follow the Java source-construction sites, in the
    // `PreLink.java:136-147` order: `_Styles` (`StylesContainer.java:696`)
    // in the PreLink segment, then FlexInit (`PreLink.java:1071`), the
    // loader subclass (`PreLink.java:1243`), and bundle-info
    // (`PreLink.java:2661`) in postRun. Each group keeps unit order.
    let extra: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].generated_kind == GeneratedKind::Styles)
        .collect();
    let mut postrun: Vec<usize> = (0..app_count)
        .filter(|&i| nodes[i].generated_kind == GeneratedKind::FlexInit)
        .collect();
    postrun.extend((0..app_count).filter(|&i| {
        matches!(
            nodes[i].generated_kind,
            GeneratedKind::SystemManagerLoader | GeneratedKind::ModuleFactoryLoader
        )
    }));
    postrun
        .extend((0..app_count).filter(|&i| nodes[i].generated_kind == GeneratedKind::BundleInfo));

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

    let (deferred, hosts_with_watcher, lib_mint) = super::deferred::compute_deferred(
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

    // Library units first compiled in the second B1 iteration have
    // no SWC-cache typeInfo (`unitsReset` cleared it via
    // `removeTypeInfo`, CompilationUnit.java:387): their `analyze1`
    // runs FlowAnalyzer and mints (AbcCompiler.java:288-318), unlike
    // library units compiled in the first iteration.
    for &mint_node in &lib_mint {
        if deferred.contains(&mint_node) {
            nodes[mint_node].cached_typeinfo = false;
        }
    }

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
            factor: f64::from(factor),
        },
        roots,
        extra,
        postrun,
        builtin_nodes,
        app_node_of_unit,
    }
}
