//! Explicit-id and legacy chain emission for WatcherSetupUtil
//! (`WatcherSetupUtil.vm` `writeWatcher`/`writeWatcherBottom`).

use std::collections::HashMap;
use std::fmt::Write as _;

use super::segments::{
    ae_expr, classpw_node_line, fr_node_line, repcomp_node_line, seg_base, seg_events,
    seg_explicit_id, seg_is_classpw, seg_is_fr, seg_is_repcomp, seg_is_repitem, seg_is_static,
    seg_is_suppressed, seg_root_class, seg_static,
};

/// One emitted root tree: binding id, root segment, and nodes as
/// `(watcher id, parent watcher id, segment)`.
type ChainGroup = (usize, String, Vec<(usize, usize, String)>);

/// Assign watcher ids in emission order, merging chains that share
/// a binding id and root segment and whose tails are all
/// array-element segments under the first chain's root.
fn chain_groups(ordered: Vec<&(usize, Vec<String>)>) -> Vec<ChainGroup> {
    let mut groups: Vec<ChainGroup> = Vec::new();
    let mut next = 0usize;
    for (bid, chain) in ordered {
        let root_seg = chain[0].clone();
        let ae_only = chain[1..].iter().all(|s| s.starts_with('['));
        let merge_into = if ae_only {
            groups
                .iter()
                .position(|(b, r, _)| b == bid && *r == root_seg)
        } else {
            None
        };
        let (group_idx, mut parent) = if let Some(gi) = merge_into {
            (gi, groups[gi].2[0].0)
        } else {
            let rid = next;
            next += 1;
            groups.push((*bid, root_seg.clone(), vec![(rid, rid, root_seg)]));
            (groups.len() - 1, rid)
        };
        for seg in chain.iter().skip(1) {
            groups[group_idx].2.push((next, parent, seg.clone()));
            parent = next;
            next += 1;
        }
    }
    groups
}

/// One explicit-id watcher node: Java watcher id, parent node
/// index, base segment (explicit `:id` suffix stripped), and the
/// binding ids listening on it in encounter order.
struct ExplicitNode {
    id: usize,
    parent: Option<usize>,
    seg: String,
    bids: Vec<usize>,
}

/// Merge explicit-id chains into watcher nodes by id (shared
/// roots/children keep their first id and accumulate listeners),
/// returning nodes plus root node indices in encounter order.
fn explicit_nodes(chains: &[&(usize, Vec<String>)]) -> (Vec<ExplicitNode>, Vec<usize>) {
    let mut nodes: Vec<ExplicitNode> = Vec::new();
    let mut by_id: HashMap<usize, usize> = HashMap::new();
    let mut roots: Vec<usize> = Vec::new();
    for (bid, chain) in chains {
        let mut parent: Option<usize> = None;
        for seg in chain {
            let id = seg_explicit_id(seg).unwrap_or(0);
            let idx = if let Some(&ni) = by_id.get(&id) {
                ni
            } else {
                let ni = nodes.len();
                by_id.insert(id, ni);
                nodes.push(ExplicitNode {
                    id,
                    parent,
                    seg: seg_base(seg).to_string(),
                    bids: Vec::new(),
                });
                if parent.is_none() {
                    roots.push(ni);
                }
                ni
            };
            if !nodes[idx].bids.contains(bid) {
                nodes[idx].bids.push(*bid);
            }
            parent = Some(idx);
        }
    }
    (nodes, roots)
}

/// `writeWatcher` + `writeWatcherBottom` for explicit-id chains:
/// roots in creation (encounter) order, constructions per root tree
/// in creation (id) order, then bottoms per root. Root order is
/// not behavioral (watchers are registered by id in the `watchers`
/// array), so encounter order replaces the reference `HashMap`
/// bucket walk.
pub(super) fn emit_explicit_chains(
    out: &mut String,
    chains: &[&(usize, Vec<String>)],
    main_class: &str,
) {
    let (nodes, roots) = explicit_nodes(chains);
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for ni in 0..nodes.len() {
        let mut r = ni;
        while let Some(p) = nodes[r].parent {
            r = p;
        }
        groups.entry(r).or_default().push(ni);
    }
    let mut ordered_groups: Vec<Vec<usize>> = Vec::with_capacity(roots.len());
    for ri in &roots {
        let mut members = groups.remove(ri).unwrap_or_default();
        members.sort_by_key(|&ni| nodes[ni].id);
        ordered_groups.push(members);
    }
    for members in &ordered_groups {
        for &ni in members {
            let parent_id = nodes[ni].parent.map(|p| nodes[p].id);
            emit_explicit_node(out, &nodes[ni], parent_id, main_class);
        }
    }
    for (members, ri) in ordered_groups.iter().zip(&roots) {
        let root = &nodes[*ri];
        if seg_is_suppressed(&root.seg) {
            // Suppressed root: no bottom instructions (template
            // `writeWatcherBottom` writes only its comment).
        } else if let Some(class) = seg_root_class(&root.seg) {
            // Root carrying a class name (static leaf, classed FR,
            // class-rooted PW): import + reparent to the class
            // (`WatcherSetupUtil.vm:93-95`).
            let _ = writeln!(out, "        import {class};");
            let _ = writeln!(out, "        watchers[{}].updateParent({class});", root.id);
        } else {
            let _ = writeln!(out, "        watchers[{}].updateParent(target);", root.id);
        }
        for &ni in members.iter().skip(1) {
            let node = &nodes[ni];
            if seg_is_suppressed(&node.seg) {
                continue;
            }
            let parent = &nodes[node.parent.unwrap_or(ni)];
            if seg_is_suppressed(&parent.seg) {
                continue;
            }
            let parent_id = parent.id;
            if seg_is_fr(&node.seg) {
                // `writeEvaluationWatcherPart` (`WatcherSetupUtil.vm:61-66,73-75`).
                let _ = writeln!(
                    out,
                    "        watchers[{}].parentWatcher = watchers[{parent_id}];",
                    node.id
                );
            }
            if node.seg.starts_with('[') {
                let _ = writeln!(
                    out,
                    "        watchers[{}].arrayWatcher = watchers[{parent_id}];",
                    node.id
                );
            }
            let _ = writeln!(
                out,
                "        watchers[{parent_id}].addChild(watchers[{}]);",
                node.id
            );
        }
    }
}

/// One explicit-id watcher construction line.
fn emit_explicit_node(
    out: &mut String,
    node: &ExplicitNode,
    parent_id: Option<usize>,
    main_class: &str,
) {
    // Suppressed watchers write no construction (their id is only
    // consumed, `PropertyWatcher.java:98-101`).
    if seg_is_suppressed(&node.seg) {
        return;
    }
    let listeners = node
        .bids
        .iter()
        .map(|b| format!("bindings[{b}]"))
        .collect::<Vec<_>>()
        .join(", ");
    let id = node.id;
    if seg_is_repcomp(&node.seg) {
        if let Some(line) = repcomp_node_line(id, &node.seg, &listeners) {
            out.push_str(&line);
        }
    } else if seg_is_repitem(&node.seg) {
        // `writeRepeaterItemWatcher` (`WatcherSetupUtil.vm:150-152`).
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.RepeaterItemWatcher(watchers[{}]);",
            parent_id.unwrap_or(0)
        );
    } else if seg_is_fr(&node.seg) {
        if let Some(line) = fr_node_line(
            id,
            &node.seg,
            node.bids.first().copied().unwrap_or(0),
            node.parent.is_some(),
        ) {
            out.push_str(&line);
        }
    } else if seg_is_classpw(&node.seg) {
        if let Some(line) =
            classpw_node_line(id, &node.seg, &listeners, node.parent.is_some(), main_class)
        {
            out.push_str(&line);
        }
    } else if seg_is_static(&node.seg) {
        if let Some((class, name, events)) = seg_static(&node.seg) {
            // `WatcherSetupUtil.vm:133-141`: the static getter is
            // passed only with no parent and no (other) class name —
            // a document-class static (`class == main_class`) keeps it.
            let getter =
                if node.parent.is_some() || class.as_deref().is_some_and(|c| c != main_class) {
                    "null"
                } else {
                    "staticPropertyGetter"
                };
            let _ = writeln!(
                out,
                "        watchers[{id}] = new mx.binding.StaticPropertyWatcher(\"{name}\", {events}, [{listeners}], {getter});"
            );
        }
    } else if let Some(expr) = node.seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.ArrayElementWatcher(target, function():* {{ return {}; }}, [{listeners}]);",
            ae_expr(expr)
        );
    } else if node.seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = node.seg.split('@').next().unwrap_or("");
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.XMLWatcher(\"{name}\", [{listeners}]);"
        );
    } else {
        let (name, events) = seg_events(&node.seg);
        let getter = if node.parent.is_none() {
            "propertyGetter"
        } else {
            "null"
        };
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.PropertyWatcher(\"{name}\", {events}, [{listeners}], {getter});"
        );
    }
}

/// `writeWatcher` + `writeWatcherBottom` for property chains: one
/// watcher per encoded segment (`PropertyWatcher`/`XMLWatcher`/
/// `ArrayElementWatcher`/`RepeaterItemWatcher`/statics/FR), then
/// per-root bottoms. Roots emit in creation (encounter) order —
/// not behavioral (watchers register by id), replacing the
/// reference `HashMap` bucket walk over root names.
pub(super) fn emit_property_chains(
    out: &mut String,
    chains: &[(usize, Vec<String>)],
    main_class: &str,
) {
    let chains: Vec<&(usize, Vec<String>)> = chains
        .iter()
        .filter(|(_, chain)| !chain.is_empty())
        .collect();
    if !chains.is_empty()
        && chains
            .iter()
            .all(|(_, chain)| chain.iter().all(|s| seg_explicit_id(s).is_some()))
    {
        emit_explicit_chains(out, &chains, main_class);
        return;
    }
    let groups = chain_groups(chains);
    for (bid, _, nodes) in &groups {
        for (pos, (id, parent, seg)) in nodes.iter().enumerate() {
            emit_legacy_watch_node(out, *bid, pos, *id, *parent, seg, main_class);
        }
    }
    for (_, _, nodes) in &groups {
        if let Some((&(root, _, ref root_seg), _)) = nodes.split_first() {
            if seg_is_suppressed(root_seg) {
                // Suppressed root: no bottom instructions.
            } else if let Some(class) = seg_root_class(root_seg) {
                let _ = writeln!(out, "        import {class};");
                let _ = writeln!(out, "        watchers[{root}].updateParent({class});");
            } else {
                let _ = writeln!(out, "        watchers[{root}].updateParent(target);");
            }
        }
        for (id, parent, seg) in nodes.iter().skip(1) {
            if seg_is_suppressed(seg) {
                continue;
            }
            if seg_is_fr(seg) {
                let _ = writeln!(
                    out,
                    "        watchers[{id}].parentWatcher = watchers[{parent}];"
                );
            }
            if seg.starts_with('[') {
                let _ = writeln!(
                    out,
                    "        watchers[{id}].arrayWatcher = watchers[{parent}];"
                );
            }
            let _ = writeln!(out, "        watchers[{parent}].addChild(watchers[{id}]);");
        }
    }
}

/// One legacy (sequential-id) watcher construction line.
fn emit_legacy_watch_node(
    out: &mut String,
    bid: usize,
    pos: usize,
    id: usize,
    parent: usize,
    seg: &str,
    main_class: &str,
) {
    if seg_is_suppressed(seg) {
        return;
    }
    if seg_is_repcomp(seg) {
        if let Some(line) = repcomp_node_line(id, seg, &format!("bindings[{bid}]")) {
            out.push_str(&line);
        }
        return;
    }
    if seg_is_repitem(seg) {
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.RepeaterItemWatcher(watchers[{parent}]);"
        );
        return;
    }
    if seg_is_fr(seg) {
        if let Some(line) = fr_node_line(id, seg, bid, pos > 0) {
            out.push_str(&line);
        }
        return;
    }
    if seg_is_classpw(seg) {
        let listeners = format!("bindings[{bid}]");
        if let Some(line) = classpw_node_line(id, seg, &listeners, pos > 0, main_class) {
            out.push_str(&line);
        }
        return;
    }
    if seg_is_static(seg) {
        if let Some((class, name, events)) = seg_static(seg) {
            let getter = if pos == 0 && (class.is_none() || class.as_deref() == Some(main_class)) {
                "staticPropertyGetter"
            } else {
                "null"
            };
            let _ = writeln!(
                out,
                "        watchers[{id}] = new mx.binding.StaticPropertyWatcher(\"{name}\", {events}, [bindings[{bid}]], {getter});"
            );
        }
        return;
    }
    if let Some(expr) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.ArrayElementWatcher(target, function():* {{ return {}; }}, [bindings[{bid}]]);",
            ae_expr(expr)
        );
        return;
    }
    if seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = seg.split('@').next().unwrap_or("");
        let _ = writeln!(
            out,
            "        watchers[{id}] = new mx.binding.XMLWatcher(\"{name}\", [bindings[{bid}]]);"
        );
        return;
    }
    let (name, events) = seg_events(seg);
    let getter = if pos == 0 { "propertyGetter" } else { "null" };
    let _ = writeln!(
        out,
        "        watchers[{id}] = new mx.binding.PropertyWatcher(\"{name}\", {events}, [bindings[{bid}]], {getter});"
    );
}
