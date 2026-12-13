//! `DependencyWalker.traverse`-faithful emission order.
//!
//! Java map: `FlexMovie.generate` exports each frame by traversing from
//! the frame classes (`FlexMovie.prelink` buildFrames: main def +
//! resource bundles + extra classes, loader chain first). The walker
//! keeps a FIFO queue of resolved contexts; popping a context runs a
//! DFS over its prerequisites (`pi`, consumed in `HashSet` iteration
//! order) visiting prerequisites before the unit, then enqueues its
//! dependencies (`di`, same iteration order). Shared `visited` state
//! carries across frames, so the loader frame's closure never
//! re-exports on the app frame.
//!
//! The port's driver previously emitted locals-then-framework, which
//! diverges from the reference frame ABC order on every preloaded
//! compile: reference frame order is the traverse visit order
//! (`flex2/linker/DependencyWalker.java:133`), with frame classes built
//! from main def + bundles + extras (`flex2/linker/FlexMovie.java:115`).
//! This module reproduces the walker over the unified
//! local+framework graph; `pi`/`di` iteration uses the JDK8
//! `HashSet<String>` bucket walk ([`crate::hashset_order`]) with the
//! `CULinkable` category insertion sequence as the within-bucket
//! tiebreak (see below).
//!
//! Insertion order into each category set is the port's recorded
//! harvest order per category (`CULinkable` inserts expressions, then
//! namespaces, then types, then extra classes) with per-category
//! membership (a name joins every category it was harvested under);
//! unclassified deps trail in the final group.
//!
//! Tolerances vs Java: a prerequisite cycle (Java throws
//! `CircularReferenceException`) is skipped rather than fatal, and
//! bare superclass names resolve through a unique-simple-name index
//! (the emitter drops packages on some bases; the report path pairs
//! these through imports — frame order only needs the node).

use std::collections::{HashMap, HashSet, VecDeque};

use super::types::LinkUnit;
use crate::FrameworkScript;
use crate::framework::is_version_stamp;
use crate::link_report::{hashset_order, hashset_order_qname};

/// One emission-order node: a local unit or a framework script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmitNode {
    /// Index into the `units` slice.
    Unit(usize),
    /// Index into the `framework` slice.
    Framework(usize),
}

fn dotted(id: &str) -> String {
    id.replace(':', ".")
}

/// Java canonical def form (`NameFormatter.toColon`): the separator
/// before the class segment is `:` (`mx.utils:MatrixUtil`). The walker
/// hashes these strings, so local dotted references must be folded
/// first — hashing the dotted form lands in the wrong JDK8 bucket.
/// Already-colon ids (catalog edges) and bare/`$` ids pass through.
fn java_form(id: &str) -> String {
    if id.contains(':') || !id.contains('.') {
        return id.to_string();
    }
    match id.rfind('.') {
        Some(i) => {
            let mut out = id.to_string();
            out.replace_range(i..=i, ":");
            out
        }
        None => id.to_string(),
    }
}

/// Dedup (canonical strings, first wins) then JDK8 `HashSet` iteration
/// order.
fn java_set_order(ids: &[String]) -> Vec<String> {
    java_order(ids, hashset_order)
}

/// Category-set iteration (`Set<Name>` in Java — [`crate::qname_hash`]
/// buckets): the within-category walk feeding the final deps tiebreak.
fn java_group_order(ids: &[String]) -> Vec<String> {
    java_order(ids, hashset_order_qname)
}

fn java_order(ids: &[String], walk: fn(Vec<String>, usize) -> Vec<String>) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut uniq: Vec<String> = Vec::with_capacity(ids.len());
    for id in ids {
        let canon = java_form(id);
        if seen.insert(canon.clone()) {
            uniq.push(canon);
        }
    }
    let n = uniq.len();
    walk(uniq, n)
}

struct Graph {
    /// Unified node count (locals, then framework scripts).
    count: usize,
    /// `pi`/`di` edges per node, already in Java `HashSet` order.
    pres: Vec<Vec<String>>,
    deps: Vec<Vec<String>>,
    /// Dotted def → node (first wins: locals before framework).
    by_def: HashMap<String, usize>,
    /// Simple name → nodes (bare-base fallback, unique hits only).
    by_simple: HashMap<String, Vec<usize>>,
}

impl Graph {
    fn build(units: &[LinkUnit], framework: &[FrameworkScript]) -> Self {
        let count = units.len() + framework.len();
        let mut pres: Vec<Vec<String>> = Vec::with_capacity(count);
        let mut deps: Vec<Vec<String>> = Vec::with_capacity(count);
        for unit in units {
            // Internal/version-stamp units never export (mirrors the
            // driver's emission filters); their defs stay unmapped so
            // references to them resolve as externs, like Java.
            let skipped = unit.name.starts_with("internal:")
                || is_version_stamp(&unit.name, &unit.definitions);
            let mut pre: Vec<String> = Vec::new();
            if !skipped {
                pre.extend(unit.inherits.iter().cloned());
                for id in crate::unit_inheritance(&unit.abc) {
                    if !pre.iter().any(|p| dotted(p) == dotted(&id)) {
                        pre.push(id);
                    }
                }
            }
            let pre_keys: HashSet<String> = pre.iter().map(|p| dotted(p)).collect();
            let own: HashSet<String> = unit.definitions.iter().map(|d| dotted(d)).collect();
            let mut dep: Vec<String> = Vec::new();
            if !skipped {
                dep = local_dep_insertion(unit, &pre_keys, &own);
            }
            pres.push(java_set_order(&pre));
            deps.push(java_set_order(&dep));
        }
        for script in framework {
            let pre_keys: HashSet<String> = script.pres.iter().map(|p| dotted(p)).collect();
            // `CULinkable` insertion order (category bucket walks) is
            // the within-bucket tiebreak; hand-built scripts without it
            // fall back to the flat `deps` list.
            let base: &[String] = if script.deps_insertion.is_empty() {
                &script.deps
            } else {
                &script.deps_insertion
            };
            let dep: Vec<String> = base
                .iter()
                .filter(|d| !pre_keys.contains(&dotted(d)))
                .cloned()
                .collect();
            pres.push(java_set_order(&script.pres));
            deps.push(java_set_order(&dep));
        }
        let mut by_def: HashMap<String, usize> = HashMap::new();
        let mut by_simple: HashMap<String, Vec<usize>> = HashMap::new();
        let mut register = |node: usize, defs: &[String]| {
            for def in defs {
                by_def.entry(dotted(def)).or_insert(node);
                let simple = def
                    .rsplit(['.', ':'])
                    .next()
                    .unwrap_or(def.as_str())
                    .to_string();
                by_simple.entry(simple).or_default().push(node);
            }
        };
        for (i, unit) in units.iter().enumerate() {
            if unit.name.starts_with("internal:") || is_version_stamp(&unit.name, &unit.definitions)
            {
                continue;
            }
            register(i, &unit.definitions);
        }
        for (j, script) in framework.iter().enumerate() {
            register(units.len() + j, &script.defs);
        }
        Self {
            count,
            pres,
            deps,
            by_def,
            by_simple,
        }
    }

    fn resolve(&self, id: &str) -> Option<usize> {
        if let Some(&n) = self.by_def.get(&dotted(id)) {
            return Some(n);
        }
        if !id.contains(['.', ':', '$'])
            && let Some(nodes) = self.by_simple.get(id)
            && nodes.len() == 1
        {
            return nodes.first().copied();
        }
        None
    }
}

/// One `DependencyWalker.traverse` pass: FIFO queue of seeds, DFS over
/// prerequisites (post-order visit), dependencies enqueued on visit.
/// `visited` carries across frames (Java `LinkState.vmap`); nodes are
/// appended to `order` in visit order.
fn traverse(graph: &Graph, seeds: &[String], visited: &mut HashSet<usize>, order: &mut Vec<usize>) {
    let mut queue: VecDeque<usize> = VecDeque::new();
    for seed in seeds {
        if let Some(n) = graph.resolve(seed)
            && !visited.contains(&n)
        {
            queue.push_back(n);
        }
    }
    while let Some(qc) = queue.pop_front() {
        if visited.contains(&qc) {
            continue;
        }
        let mut stack: Vec<usize> = vec![qc];
        while let Some(&c) = stack.last() {
            if visited.contains(&c) {
                stack.pop();
                continue;
            }
            let next_pre = graph.pres[c]
                .iter()
                .filter_map(|p| graph.resolve(p))
                .find(|&pn| pn != c && !visited.contains(&pn) && !stack.contains(&pn));
            if let Some(pn) = next_pre {
                stack.push(pn);
                continue;
            }
            visited.insert(c);
            order.push(c);
            stack.pop();
            for d in &graph.deps[c] {
                if let Some(dn) = graph.resolve(d)
                    && !visited.contains(&dn)
                {
                    queue.push_back(dn);
                }
            }
        }
    }
}

/// `CULinkable` insertion sequence for a compiled unit: expressions,
/// namespaces, types category sets (each in its own `HashSet<Name>`
/// iteration order), then unclassified deps, then extra classes — the
/// within-bucket tiebreak of the final deps walk (mirrors the
/// framework `deps_insertion` reconstruction). Per-category membership
/// (Java's sets are independent): a name joins every category group
/// its recorded codes name; unclassified names trail in the last
/// group, inheritance-only names feed `pres` only.
fn local_dep_insertion(
    unit: &LinkUnit,
    pre_keys: &HashSet<String>,
    own: &HashSet<String>,
) -> Vec<String> {
    let mut grouped: [Vec<String>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (index, r) in unit.references.iter().enumerate() {
        if pre_keys.contains(&dotted(r)) || own.contains(&dotted(r)) {
            continue;
        }
        let kinds = unit.dep_kinds.get(index).map_or("", String::as_str);
        if kinds.contains('e') {
            grouped[0].push(r.clone());
        }
        if kinds.contains('n') {
            grouped[1].push(r.clone());
        }
        if kinds.contains('s') {
            grouped[2].push(r.clone());
        }
        if kinds.is_empty() {
            grouped[3].push(r.clone());
        }
    }
    let mut dep: Vec<String> = Vec::new();
    for group in grouped {
        dep.extend(java_group_order(&group));
    }
    dep.extend(unit.extra_classes.iter().cloned());
    dep
}

fn to_node(units_len: usize, n: usize) -> EmitNode {
    if n < units_len {
        EmitNode::Unit(n)
    } else {
        EmitNode::Framework(n - units_len)
    }
}

/// Frame emission orders: loader frame first (when `loader_seeds` is
/// non-empty), then the app frame, sharing visited state exactly like
/// `FlexMovie`'s per-frame `traverse` calls. Returns
/// `(loader_order, app_order)` in visit order.
#[must_use]
pub fn emission_order(
    units: &[LinkUnit],
    framework: &[FrameworkScript],
    loader_seeds: &[String],
    app_seeds: &[String],
) -> (Vec<EmitNode>, Vec<EmitNode>) {
    let graph = Graph::build(units, framework);
    let _ = graph.count;
    let mut visited: HashSet<usize> = HashSet::new();
    let mut loader: Vec<usize> = Vec::new();
    if !loader_seeds.is_empty() {
        traverse(&graph, loader_seeds, &mut visited, &mut loader);
    }
    let mut app: Vec<usize> = Vec::new();
    traverse(&graph, app_seeds, &mut visited, &mut app);
    (
        loader.iter().map(|&n| to_node(units.len(), n)).collect(),
        app.iter().map(|&n| to_node(units.len(), n)).collect(),
    )
}
