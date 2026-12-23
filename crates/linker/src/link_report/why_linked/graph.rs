//! `link_report::why_linked::graph`: def-to-script edges and
//! shortest pull chains from a root.

use std::collections::{HashMap, HashSet, VecDeque};

use super::WhyChainLink;
use crate::link_report::ReportScript;

pub(super) fn folded(id: &str) -> String {
    id.replace(':', ".")
}

pub(super) fn simple(id: &str) -> &str {
    id.rsplit(['.', ':']).next().unwrap_or(id)
}

pub(super) struct Graph {
    /// Outgoing script edges `(target, via def id)`, sorted by target
    /// name then via id, self-edges dropped.
    pub(super) out: Vec<Vec<(usize, String)>>,
    /// Direct pullers per script (indices, sorted by name).
    pub(super) parents: Vec<Vec<usize>>,
    /// Folded def -> owning script (first in report order wins, like
    /// the emission graph's `by_def`).
    by_def: HashMap<String, usize>,
    /// Simple def name -> owning scripts (bare-edge fallback).
    by_simple: HashMap<String, Vec<usize>>,
}

impl Graph {
    pub(super) fn build(scripts: &[ReportScript]) -> Self {
        let mut by_def: HashMap<String, usize> = HashMap::new();
        let mut by_simple: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, script) in scripts.iter().enumerate() {
            for def in &script.defs {
                by_def.entry(folded(def)).or_insert(index);
                let owners = by_simple.entry(simple(def).to_string()).or_default();
                if owners.last() != Some(&index) {
                    owners.push(index);
                }
            }
        }
        let graph = Graph {
            out: Vec::new(),
            parents: Vec::new(),
            by_def,
            by_simple,
        };
        let mut out: Vec<Vec<(usize, String)>> = Vec::with_capacity(scripts.len());
        let mut parents: Vec<Vec<usize>> = vec![Vec::new(); scripts.len()];
        for (index, script) in scripts.iter().enumerate() {
            let mut edges: Vec<(usize, String)> = Vec::new();
            for id in script.pres.iter().chain(&script.deps) {
                let Some(target) = graph.resolve(id) else {
                    continue;
                };
                if target != index {
                    edges.push((target, id.clone()));
                }
            }
            edges.sort_by(|a, b| {
                scripts[a.0]
                    .name
                    .cmp(&scripts[b.0].name)
                    .then_with(|| a.1.cmp(&b.1))
            });
            edges.dedup_by(|a, b| a.0 == b.0 && folded(&a.1) == folded(&b.1));
            for (target, _) in &edges {
                if !parents[*target].contains(&index) {
                    parents[*target].push(index);
                }
            }
            out.push(edges);
        }
        for pullers in &mut parents {
            pullers.sort_by(|&a, &b| scripts[a].name.cmp(&scripts[b].name));
            pullers.dedup();
        }
        Graph {
            out,
            parents,
            ..graph
        }
    }

    pub(super) fn resolve(&self, id: &str) -> Option<usize> {
        if let Some(&owner) = self.by_def.get(&folded(id)) {
            return Some(owner);
        }
        if !id.contains(['.', ':', '$', '*'])
            && let Some(owners) = self.by_simple.get(id)
            && owners.len() == 1
        {
            return owners.first().copied();
        }
        None
    }
}

/// Shortest chains from `root` to every script (`None` = unreached).
pub(super) fn chains_from(
    graph: &Graph,
    names: &[String],
    root: usize,
) -> Vec<Option<Vec<WhyChainLink>>> {
    let mut parent: Vec<Option<(usize, String)>> = vec![None; names.len()];
    let mut seen: HashSet<usize> = HashSet::from([root]);
    let mut queue: VecDeque<usize> = VecDeque::from([root]);
    while let Some(node) = queue.pop_front() {
        for (target, via) in graph.out.get(node).into_iter().flatten() {
            if seen.insert(*target) {
                parent[*target] = Some((node, via.clone()));
                queue.push_back(*target);
            }
        }
    }
    (0..names.len())
        .map(|target| {
            if !seen.contains(&target) {
                return None;
            }
            let mut steps = Vec::new();
            let mut walk = target;
            loop {
                let (step, prev) = match parent.get(walk).and_then(|p| p.as_ref()) {
                    Some((prev, via)) => (
                        WhyChainLink {
                            script: names[walk].clone(),
                            via_def: Some(via.clone()),
                        },
                        Some(*prev),
                    ),
                    None => (
                        WhyChainLink {
                            script: names[walk].clone(),
                            via_def: None,
                        },
                        None,
                    ),
                };
                steps.push(step);
                match prev {
                    Some(p) => walk = p,
                    None => break,
                }
            }
            steps.reverse();
            Some(steps)
        })
        .collect()
}

pub(super) fn resolve_root(graph: &Graph, scripts: &[ReportScript], token: &str) -> Option<usize> {
    if let Some(found) = scripts.iter().position(|s| s.name == token) {
        return Some(found);
    }
    graph.resolve(token)
}
