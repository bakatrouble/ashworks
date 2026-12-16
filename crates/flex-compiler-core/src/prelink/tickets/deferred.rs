//! First-iteration deferred set: units Java appends only in the
//! second B1 iteration, after the host-generate circularity reset.
//! Seeds are host deps the first iteration resolves through the
//! host's import frame (explicit single-type imports of the
//! generated AS with expression-only edges), plus the
//! watcher-interface units; catalog component classes append in
//! the first iteration via container symbol paths and are never
//! seeds. The deferred closure is everything reachable from the
//! seeds without crossing host seed edges or already-reached units.

use std::collections::{HashMap, HashSet};

use super::graph::Catalog;
use super::sim::{Dep, NodeKind, TicketNode, has_ext};
use crate::CompilationUnit;

fn dotted(name: &str) -> String {
    name.replace(':', ".")
}

/// Explicit single-type imports of a generated AS body (`import
/// a.b.C;` lines) — the import-frame input of the deferred rule.
fn explicit_imports(text: &str) -> HashSet<String> {
    let mut imports = HashSet::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("import ") else {
            continue;
        };
        let name = rest
            .trim_end_matches(';')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if !name.is_empty() {
            imports.insert(name.to_string());
        }
    }
    imports
}

/// Library units reachable from library seeds through library
/// units only: Java first compiles these in iteration 2 (cached
/// typeInfo cleared by `unitsReset`, so they mint). Library deps
/// of deferred application units compile in iteration 1 — the
/// application unit's own first iteration resolves them — and keep
/// cache typeInfo, so they never mint.
fn lib_seed_closure(nodes: &[TicketNode], seeds: &HashSet<usize>) -> HashSet<usize> {
    let mut lib_mint: HashSet<usize> = HashSet::new();
    let mut stack: Vec<usize> = seeds
        .iter()
        .copied()
        .filter(|&seed| matches!(nodes[seed].kind, NodeKind::Swc | NodeKind::Player))
        .collect();
    while let Some(node) = stack.pop() {
        if !lib_mint.insert(node) {
            continue;
        }
        for slot_deps in nodes[node].deps.iter() {
            for dep in slot_deps {
                let Dep::Node(target) = dep else { continue };
                if matches!(nodes[*target].kind, NodeKind::Swc | NodeKind::Player) {
                    stack.push(*target);
                }
            }
        }
    }
    lib_mint
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "flat deferred-set inputs mirroring the simulation graph; a params struct would scatter the build call"
)]
pub(super) fn compute_deferred<K>(
    nodes: &[TicketNode],
    resolver: &HashMap<K, Dep>,
    catalog: &Catalog,
    units: &[CompilationUnit],
    app_node_of_unit: &[Option<usize>],
    roots: &[usize],
    builtin_nodes: &[usize],
    extra: &[usize],
    postrun: &[usize],
    watcher_nodes: &[usize],
) -> (HashSet<usize>, Vec<usize>, HashSet<usize>)
where
    K: std::hash::Hash + Eq + std::borrow::Borrow<str>,
{
    // Watcher-companion defs (kind-carrying units, see `graph`):
    // host edges to them are not dep edges in iteration 1.
    let watcher_defs: HashSet<String> = watcher_nodes
        .iter()
        .flat_map(|&watcher| nodes[watcher].defs.iter().cloned())
        .collect();
    let resolve = |name: &str| -> Dep {
        let key = dotted(name);
        if watcher_defs.contains(&key) {
            return Dep::Unresolved;
        }
        if let Some(dep) = resolver.get(key.as_str()) {
            return *dep;
        }
        if catalog.player_defs.contains(&key) {
            return Dep::Player;
        }
        Dep::Unresolved
    };
    // Watcher-interface units: inheritance deps of watcher units.
    let mut iface: HashSet<usize> = HashSet::new();
    for &watcher in watcher_nodes {
        for dep in &nodes[watcher].deps[0] {
            if let Dep::Node(target) = dep {
                iface.insert(*target);
            }
        }
    }
    let hosts: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.kind == NodeKind::As && has_ext(&node.name, "mxml"))
        .map(|(index, _)| index)
        .collect();
    let hostset: HashSet<usize> = hosts.iter().copied().collect();
    let hosts_with_watcher: Vec<usize> = hosts
        .iter()
        .copied()
        .filter(|&host| {
            watcher_nodes.iter().any(|&watcher| {
                nodes[watcher].defs.first().is_some_and(|def| {
                    nodes[host]
                        .raw_deps
                        .iter()
                        .any(|(name, _)| dotted(name) == *def)
                })
            })
        })
        .collect();
    // Explicit imports per host from its generated AS (present once
    // the host generated; empty before that, mirroring the offline
    // rule's unresolved-imports branch).
    let mut gen_imports: HashMap<usize, HashSet<String>> = HashMap::new();
    for (unit_index, unit) in units.iter().enumerate() {
        if let Some(Some(node)) = app_node_of_unit.get(unit_index)
            && let Some(text) = &unit.generated_text
        {
            gen_imports.insert(*node, explicit_imports(text));
        }
    }
    let mut seeds: HashSet<usize> = HashSet::new();
    for &host in &hosts_with_watcher {
        let imports = gen_imports.get(&host).cloned().unwrap_or_default();
        for (dep_name, kinds) in nodes[host].raw_deps.iter() {
            let Dep::Node(target) = resolve(dep_name) else {
                continue;
            };
            // Deferred seeds are host deps the first iteration
            // resolves through the host's import frame (explicit
            // single-type imports with expression-only edges), plus
            // the watcher-interface units; the second iteration
            // leaves them unresolved until the closure appends them.
            let e_only = kinds.contains('e')
                && !kinds.contains('s')
                && !kinds.contains('i')
                && !kinds.contains('n');
            if iface.contains(&target)
                || (e_only && (imports.is_empty() || imports.contains(&dotted(dep_name))))
            {
                seeds.insert(target);
            }
        }
    }
    // Catalog component classes append in the first iteration via
    // container symbol paths: never deferred seeds.
    seeds.retain(|&seed| {
        nodes[seed]
            .defs
            .first()
            .is_none_or(|def| !catalog.components.contains(def))
    });
    // Library units Java first compiles in iteration 2 (cached
    // typeInfo cleared, so they mint): see `lib_seed_closure`.
    let lib_mint = lib_seed_closure(nodes, &seeds);
    let reach = |exclude_host_se: bool| -> HashSet<usize> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut stack: Vec<usize> = roots
            .iter()
            .copied()
            .chain(builtin_nodes.iter().copied())
            .collect();
        while let Some(node) = stack.pop() {
            if !seen.insert(node) {
                continue;
            }
            for (slot, slot_deps) in nodes[node].deps.iter().enumerate() {
                for dep in slot_deps {
                    let Dep::Node(target) = dep else { continue };
                    if exclude_host_se
                        && hostset.contains(&node)
                        && seeds.contains(target)
                        && slot >= 2
                    {
                        continue;
                    }
                    stack.push(*target);
                }
            }
        }
        seen
    };
    let reach_no_host_se = reach(true);
    let mut deferred: HashSet<usize> = seeds
        .into_iter()
        .filter(|seed| !reach_no_host_se.contains(seed))
        .collect();
    let later: HashSet<usize> = extra.iter().chain(postrun.iter()).copied().collect();
    let watch_ids: HashSet<usize> = watcher_nodes.iter().copied().collect();
    let mut stack: Vec<usize> = deferred.iter().copied().collect();
    while let Some(node) = stack.pop() {
        for slot_deps in nodes[node].deps.iter() {
            for dep in slot_deps {
                let Dep::Node(target) = dep else { continue };
                if reach_no_host_se.contains(target)
                    || later.contains(target)
                    || watch_ids.contains(target)
                    || hostset.contains(target)
                    || deferred.contains(target)
                {
                    continue;
                }
                deferred.insert(*target);
                stack.push(*target);
            }
        }
    }
    (deferred, hosts_with_watcher, lib_mint)
}
