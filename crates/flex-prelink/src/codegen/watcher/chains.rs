//! Explicit-id and legacy chain emission for WatcherSetupUtil
//! (`WatcherSetupUtil.vm` `writeWatcher`/`writeWatcherBottom`),
//! built as genco-as3 tokens (FLEX-231).

use std::collections::HashMap;

use genco::quote;
use genco_as3::helpers::{FunctionItem, ImportDirectiveItem, ReturnItem};

use super::super::genco_render::{Tokens, quoted, raw, seq};
use super::segments::{
    ae_expr, bindings_array, classpw_node_line, fr_node_line, repcomp_node_line, seg_base,
    seg_events, seg_explicit_id, seg_is_classpw, seg_is_fr, seg_is_repcomp, seg_is_repitem,
    seg_is_static, seg_is_suppressed, seg_root_class, seg_static,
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
pub(super) fn explicit_chains_tokens(chains: &[&(usize, Vec<String>)], main_class: &str) -> Tokens {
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
    let mut out: Vec<Tokens> = Vec::new();
    for members in &ordered_groups {
        for &ni in members {
            let parent_id = nodes[ni].parent.map(|p| nodes[p].id);
            if let Some(line) = explicit_node_tokens(&nodes[ni], parent_id, main_class) {
                out.push(line);
            }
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
            let rid = root.id;
            out.push(ImportDirectiveItem::tokens(&class));
            out.push(quote!(watchers[$rid].updateParent($class);));
        } else {
            let rid = root.id;
            out.push(quote!(watchers[$rid].updateParent(target);));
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
            let nid = node.id;
            if seg_is_fr(&node.seg) {
                // `writeEvaluationWatcherPart` (`WatcherSetupUtil.vm:61-66,73-75`).
                out.push(quote!(watchers[$nid].parentWatcher = watchers[$parent_id];));
            }
            if node.seg.starts_with('[') {
                out.push(quote!(watchers[$nid].arrayWatcher = watchers[$parent_id];));
            }
            out.push(quote!(watchers[$parent_id].addChild(watchers[$nid]);));
        }
    }
    seq(&out)
}

/// One explicit-id watcher construction line.
fn explicit_node_tokens(
    node: &ExplicitNode,
    parent_id: Option<usize>,
    main_class: &str,
) -> Option<Tokens> {
    // Suppressed watchers write no construction (their id is only
    // consumed, `PropertyWatcher.java:98-101`).
    if seg_is_suppressed(&node.seg) {
        return None;
    }
    let id = node.id;
    if seg_is_repcomp(&node.seg) {
        return repcomp_node_line(id, &node.seg, &node.bids);
    }
    if seg_is_repitem(&node.seg) {
        // `writeRepeaterItemWatcher` (`WatcherSetupUtil.vm:150-152`).
        let parent = parent_id.unwrap_or(0);
        return Some(
            quote!(watchers[$id] = new mx.binding.RepeaterItemWatcher(watchers[$parent]);),
        );
    }
    if seg_is_fr(&node.seg) {
        return fr_node_line(
            id,
            &node.seg,
            node.bids.first().copied().unwrap_or(0),
            node.parent.is_some(),
        );
    }
    if seg_is_classpw(&node.seg) {
        return classpw_node_line(id, &node.seg, &node.bids, node.parent.is_some(), main_class);
    }
    if seg_is_static(&node.seg) {
        let (class, name, events) = seg_static(&node.seg)?;
        // `WatcherSetupUtil.vm:133-141`: the static getter is
        // passed only with no parent and no (other) class name —
        // a document-class static (`class == main_class`) keeps it.
        let getter: Tokens =
            if node.parent.is_some() || class.as_deref().is_some_and(|c| c != main_class) {
                quote!(null)
            } else {
                quote!(staticPropertyGetter)
            };
        let name = quoted(&name);
        let listeners = bindings_array(&node.bids);
        return Some(
            quote!(watchers[$id] = new mx.binding.StaticPropertyWatcher($name, $events, $listeners, $getter);),
        );
    }
    if let Some(expr) = node.seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let anon = FunctionItem::tokens(
            "",
            "",
            &[],
            Some("*"),
            &ReturnItem::tokens(Some(&raw(&ae_expr(expr)))),
        );
        let listeners = bindings_array(&node.bids);
        return Some(
            quote!(watchers[$id] = new mx.binding.ArrayElementWatcher(target, $anon, $listeners);),
        );
    }
    if node.seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = node.seg.split('@').next().unwrap_or("");
        let name = quoted(name);
        let listeners = bindings_array(&node.bids);
        return Some(quote!(watchers[$id] = new mx.binding.XMLWatcher($name, $listeners);));
    }
    let (name, events) = seg_events(&node.seg);
    let getter: Tokens = if node.parent.is_none() {
        quote!(propertyGetter)
    } else {
        quote!(null)
    };
    let name = quoted(&name);
    let listeners = bindings_array(&node.bids);
    Some(
        quote!(watchers[$id] = new mx.binding.PropertyWatcher($name, $events, $listeners, $getter);),
    )
}

/// `writeWatcher` + `writeWatcherBottom` for property chains: one
/// watcher per encoded segment (`PropertyWatcher`/`XMLWatcher`/
/// `ArrayElementWatcher`/`RepeaterItemWatcher`/statics/FR), then
/// per-root bottoms. Roots emit in creation (encounter) order —
/// not behavioral (watchers register by id), replacing the
/// reference `HashMap` bucket walk over root names.
pub(super) fn property_chains_tokens(chains: &[(usize, Vec<String>)], main_class: &str) -> Tokens {
    let chains: Vec<&(usize, Vec<String>)> = chains
        .iter()
        .filter(|(_, chain)| !chain.is_empty())
        .collect();
    if !chains.is_empty()
        && chains
            .iter()
            .all(|(_, chain)| chain.iter().all(|s| seg_explicit_id(s).is_some()))
    {
        return explicit_chains_tokens(&chains, main_class);
    }
    let groups = chain_groups(chains);
    let mut out: Vec<Tokens> = Vec::new();
    for (bid, _, nodes) in &groups {
        for (pos, (id, parent, seg)) in nodes.iter().enumerate() {
            if let Some(line) = legacy_watch_node_tokens(*bid, pos, *id, *parent, seg, main_class) {
                out.push(line);
            }
        }
    }
    for (_, _, nodes) in &groups {
        if let Some((&(root, _, ref root_seg), _)) = nodes.split_first() {
            if seg_is_suppressed(root_seg) {
                // Suppressed root: no bottom instructions.
            } else if let Some(class) = seg_root_class(root_seg) {
                out.push(ImportDirectiveItem::tokens(&class));
                out.push(quote!(watchers[$root].updateParent($class);));
            } else {
                out.push(quote!(watchers[$root].updateParent(target);));
            }
        }
        for &(id, parent, ref seg) in nodes.iter().skip(1) {
            if seg_is_suppressed(seg) {
                continue;
            }
            if seg_is_fr(seg) {
                out.push(quote!(watchers[$id].parentWatcher = watchers[$parent];));
            }
            if seg.starts_with('[') {
                out.push(quote!(watchers[$id].arrayWatcher = watchers[$parent];));
            }
            out.push(quote!(watchers[$parent].addChild(watchers[$id]);));
        }
    }
    seq(&out)
}

/// One legacy (sequential-id) watcher construction line.
fn legacy_watch_node_tokens(
    bid: usize,
    pos: usize,
    id: usize,
    parent: usize,
    seg: &str,
    main_class: &str,
) -> Option<Tokens> {
    if seg_is_suppressed(seg) {
        return None;
    }
    if seg_is_repcomp(seg) {
        return repcomp_node_line(id, seg, &[bid]);
    }
    if seg_is_repitem(seg) {
        return Some(
            quote!(watchers[$id] = new mx.binding.RepeaterItemWatcher(watchers[$parent]);),
        );
    }
    if seg_is_fr(seg) {
        return fr_node_line(id, seg, bid, pos > 0);
    }
    if seg_is_classpw(seg) {
        return classpw_node_line(id, seg, &[bid], pos > 0, main_class);
    }
    if seg_is_static(seg) {
        let (class, name, events) = seg_static(seg)?;
        let getter: Tokens =
            if pos == 0 && (class.is_none() || class.as_deref() == Some(main_class)) {
                quote!(staticPropertyGetter)
            } else {
                quote!(null)
            };
        let name = quoted(&name);
        let listeners = bindings_array(&[bid]);
        return Some(
            quote!(watchers[$id] = new mx.binding.StaticPropertyWatcher($name, $events, $listeners, $getter);),
        );
    }
    if let Some(expr) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let anon = FunctionItem::tokens(
            "",
            "",
            &[],
            Some("*"),
            &ReturnItem::tokens(Some(&raw(&ae_expr(expr)))),
        );
        let listeners = bindings_array(&[bid]);
        return Some(
            quote!(watchers[$id] = new mx.binding.ArrayElementWatcher(target, $anon, $listeners);),
        );
    }
    if seg.split_once('@').is_some_and(|(_, ev)| ev == "xml") {
        let name = seg.split('@').next().unwrap_or("");
        let name = quoted(name);
        let listeners = bindings_array(&[bid]);
        return Some(quote!(watchers[$id] = new mx.binding.XMLWatcher($name, $listeners);));
    }
    let (name, events) = seg_events(seg);
    let getter: Tokens = if pos == 0 {
        quote!(propertyGetter)
    } else {
        quote!(null)
    };
    let name = quoted(&name);
    let listeners = bindings_array(&[bid]);
    Some(
        quote!(watchers[$id] = new mx.binding.PropertyWatcher($name, $events, $listeners, $getter);),
    )
}
