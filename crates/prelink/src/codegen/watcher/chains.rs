//! Explicit-id and legacy chain emission for WatcherSetupUtil
//! (`WatcherSetupUtil.vm` `writeWatcher`/`writeWatcherBottom`),
//! built as AST statements.

use std::collections::HashMap;

use ash_ast::as3::ast::{Expr, Import, ImportPath, Stmt, StmtKind};

use super::super::emit::{assign, call_stmt, ident, index_expr, member};
use super::nodes::{ExplicitNode, explicit_node, legacy_watch_node};
use super::segments::{seg_base, seg_explicit_id, seg_is_fr, seg_is_suppressed, seg_root_class};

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

fn watchers_slot(id: usize) -> Expr {
    index_expr(ident("watchers"), Expr::number(id.to_string()))
}

fn import_stmt(class: &str) -> Stmt {
    Stmt::new(StmtKind::Import(Import::new(ImportPath::parse(class))))
}

fn bottoms_for(
    out: &mut Vec<Stmt>,
    root_id: usize,
    root_seg: &str,
    members: &[(usize, usize, String)],
) {
    if seg_is_suppressed(root_seg) {
        // Suppressed root: no bottom instructions.
    } else if let Some(class) = seg_root_class(root_seg) {
        out.push(import_stmt(&class));
        out.push(call_stmt(
            member(watchers_slot(root_id), "updateParent"),
            vec![Expr::dotted(&class)],
        ));
    } else {
        out.push(call_stmt(
            member(watchers_slot(root_id), "updateParent"),
            vec![ident("target")],
        ));
    }
    for &(id, parent, ref seg) in members.iter().skip(1) {
        if seg_is_suppressed(seg) {
            continue;
        }
        if seg_is_fr(seg) {
            out.push(assign(
                member(watchers_slot(id), "parentWatcher"),
                watchers_slot(parent),
            ));
        }
        if seg.starts_with('[') {
            out.push(assign(
                member(watchers_slot(id), "arrayWatcher"),
                watchers_slot(parent),
            ));
        }
        out.push(call_stmt(
            member(watchers_slot(parent), "addChild"),
            vec![watchers_slot(id)],
        ));
    }
}

/// `writeWatcher` + `writeWatcherBottom` for explicit-id chains:
/// roots in creation (encounter) order, constructions per root tree
/// in creation (id) order, then bottoms per root. Root order is
/// not behavioral (watchers are registered by id in the `watchers`
/// array), so encounter order replaces the reference `HashMap`
/// bucket walk.
pub(super) fn explicit_chains(chains: &[&(usize, Vec<String>)], main_class: &str) -> Vec<Stmt> {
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
    let mut out: Vec<Stmt> = Vec::new();
    for members in &ordered_groups {
        for &ni in members {
            let parent_id = nodes[ni].parent.map(|p| nodes[p].id);
            if let Some(line) = explicit_node(&nodes[ni], parent_id, main_class) {
                out.push(line);
            }
        }
    }
    for (members, ri) in ordered_groups.iter().zip(&roots) {
        let root = &nodes[*ri];
        // Rebuild (id, parent, seg) triples for the shared bottoms.
        let triples: Vec<(usize, usize, String)> = members
            .iter()
            .map(|&ni| {
                let node = &nodes[ni];
                let parent = node.parent.map_or(node.id, |p| nodes[p].id);
                (node.id, parent, node.seg.clone())
            })
            .collect();
        // Suppressed members skip inside bottoms_for; parent links
        // for suppressed parents also skip there via member check
        // on the segment only (template checks both) -- explicit
        // chains additionally skip when the parent is suppressed.
        let mut filtered: Vec<(usize, usize, String)> = Vec::new();
        for (index, triple) in triples.iter().enumerate() {
            if index == 0 {
                filtered.push(triple.clone());
                continue;
            }
            let parent_seg_suppressed = triples
                .iter()
                .find(|(pid, _, _)| *pid == triple.1)
                .is_some_and(|(_, _, seg)| seg_is_suppressed(seg));
            if !parent_seg_suppressed {
                filtered.push(triple.clone());
            }
        }
        bottoms_for(&mut out, root.id, &root.seg, &filtered);
    }
    out
}

/// `writeWatcher` + `writeWatcherBottom` for property chains: one
/// watcher per encoded segment (`PropertyWatcher`/`XMLWatcher`/
/// `ArrayElementWatcher`/`RepeaterItemWatcher`/statics/FR), then
/// per-root bottoms. Roots emit in creation (encounter) order —
/// not behavioral (watchers register by id), replacing the
/// reference `HashMap` bucket walk over root names.
pub(super) fn property_chains(chains: &[(usize, Vec<String>)], main_class: &str) -> Vec<Stmt> {
    let chains: Vec<&(usize, Vec<String>)> = chains
        .iter()
        .filter(|(_, chain)| !chain.is_empty())
        .collect();
    if !chains.is_empty()
        && chains
            .iter()
            .all(|(_, chain)| chain.iter().all(|s| seg_explicit_id(s).is_some()))
    {
        return explicit_chains(&chains, main_class);
    }
    let groups = chain_groups(chains);
    let mut out: Vec<Stmt> = Vec::new();
    for (bid, _, nodes) in &groups {
        for (pos, (id, parent, seg)) in nodes.iter().enumerate() {
            if let Some(line) = legacy_watch_node(*bid, pos, *id, *parent, seg, main_class) {
                out.push(line);
            }
        }
    }
    for (_, _, nodes) in &groups {
        if let Some((&(root, _, ref root_seg), _)) = nodes.split_first() {
            bottoms_for(&mut out, root, root_seg, nodes);
        }
    }
    out
}
