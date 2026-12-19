//! Dependency-traverse emission order.
//!
//! `FlexMovie.generate` exports each frame by traversing from the
//! frame classes (main def + resource bundles + extra classes, loader
//! chain first). The walker keeps a FIFO queue of resolved contexts;
//! popping a context runs a DFS over its prerequisites visiting
//! prerequisites before the unit, then enqueues its dependencies.
//! Shared `visited` state carries across frames, so the loader frame's
//! closure never re-exports on the app frame.
//!
//! Ordering (batch 1 of `plan-parity-phaseout.md`): prerequisites and
//! dependencies are consumed in the port's recorded order — catalog
//! order for framework scripts, harvest order for local units
//! (expressions, then namespaces, then types, then extra classes,
//! per-category membership: a name joins every category it was
//! harvested under; unclassified deps trail). The reference consumed
//! Java `HashSet` bucket order; that tiebreak was incidental — the
//! functional requirements are the DFS post-order (prerequisites
//! before dependants), classification into `pi`/`di`, and determinism,
//! all preserved here.
//!
//! Tolerances vs Java: a prerequisite cycle (Java throws
//! `CircularReferenceException`) is skipped rather than fatal, and
//! bare superclass names resolve through a unique-simple-name index
//! (the emitter drops packages on some bases; the report path pairs
//! these through imports — frame order only needs the node).
//!
//! The same recorded-order walk also orders movie asset staging
//! (`Frame.addExport` define order, `Frame.java:115-123`): the
//! reference consumed Java `HashSet` bucket order there
//! (`CULinkable.java:42-47,122-124`), but define/export order is
//! not runtime-observable — membership and prereq-first topology
//! are, and both are preserved. The bucket walk (and the
//! `link/java_hash` simulation behind it) was deleted in the
//! parity phase-out (R3); the tag-stream/`SymbolClass`
//! comparator masks cover the order change.

use std::collections::{HashMap, HashSet, VecDeque};

use super::types::LinkUnit;
use crate::FrameworkScript;
use crate::framework::is_version_stamp;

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

/// Canonical def form: the separator before the class segment is `:`
/// (`mx.utils:MatrixUtil`), matching catalog edges so local dotted
/// references resolve against them. Already-colon ids and bare/`$` ids
/// pass through.
fn folded_form(id: &str) -> String {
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

/// Dedup canonical strings (first wins), keeping recorded order.
fn recorded_order(ids: &[String]) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut uniq: Vec<String> = Vec::with_capacity(ids.len());
    for id in ids {
        let canon = folded_form(id);
        if seen.insert(canon.clone()) {
            uniq.push(canon);
        }
    }
    uniq
}

struct Graph {
    /// `pi`/`di` edges per node, in recorded (deterministic) order.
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
                pre.extend(unit.inherits.iter().map(|qname| qname.dotted().to_string()));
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
            pres.push(recorded_order(&pre));
            deps.push(recorded_order(&dep));
        }
        for script in framework {
            let pre_keys: HashSet<String> = script.pres.iter().map(|p| dotted(p)).collect();
            // Category-grouped recorded order; hand-built scripts
            // without it fall back to the flat `deps` list.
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
            pres.push(recorded_order(&script.pres));
            deps.push(recorded_order(&dep));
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
/// appended to `order` in visit order. Edges are consumed in
/// recorded order.
fn traverse(graph: &Graph, seeds: &[String], visited: &mut HashSet<usize>, order: &mut Vec<usize>) {
    let pres_of = |c: usize| -> &[String] { &graph.pres[c] };
    let deps_of = |c: usize| -> &[String] { &graph.deps[c] };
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
            let next_pre = pres_of(c)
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
            for d in deps_of(c) {
                if let Some(dn) = graph.resolve(d)
                    && !visited.contains(&dn)
                {
                    queue.push_back(dn);
                }
            }
        }
    }
}

/// Recorded insertion sequence for a compiled unit: expressions,
/// namespaces, types category groups (each in recorded harvest order),
/// then unclassified deps, then extra classes (mirrors the framework
/// `deps_insertion` reconstruction). Per-category membership: a name
/// joins every category group its recorded codes name; unclassified
/// names trail in the last group, inheritance-only names feed `pres`
/// only.
fn local_dep_insertion(
    unit: &LinkUnit,
    pre_keys: &HashSet<String>,
    own: &HashSet<String>,
) -> Vec<String> {
    let mut grouped: [Vec<String>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (index, r) in unit.references.iter().enumerate() {
        let dotted = r.dotted().to_string();
        if pre_keys.contains(&dotted) || own.contains(&dotted) {
            continue;
        }
        let kinds = unit
            .dep_kinds
            .get(index)
            .copied()
            .unwrap_or(flex_ids::DepKinds::NONE);
        if kinds.contains(flex_ids::DepKinds::EXPRESSION) {
            grouped[0].push(dotted.clone());
        }
        if kinds.contains(flex_ids::DepKinds::NAMESPACE) {
            grouped[1].push(dotted.clone());
        }
        if kinds.contains(flex_ids::DepKinds::SIGNATURE) {
            grouped[2].push(dotted.clone());
        }
        if kinds.is_empty() {
            grouped[3].push(dotted);
        }
    }
    let mut dep: Vec<String> = Vec::new();
    for group in grouped {
        dep.extend(recorded_order(&group));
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
/// `(loader_order, app_order)` in visit order. This recorded-order
/// walk is both the ABC-merge order and the movie asset-staging
/// order (owning-unit position, `Frame.addExport` define order).
#[must_use]
pub fn emission_order(
    units: &[LinkUnit],
    framework: &[FrameworkScript],
    loader_seeds: &[String],
    app_seeds: &[String],
) -> (Vec<EmitNode>, Vec<EmitNode>) {
    let graph = Graph::build(units, framework);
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
