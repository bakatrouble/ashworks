//! `link_report::why_linked`: size / dependency attribution over an
//! existing [`LinkReport`] (additive sibling of the Java-faithful XML
//! [`super::render_link_report`], whose format is unchanged).
//!
//! The link report already carries exactly the graph this analysis
//! needs at link time: every included script with its definitions,
//! prerequisite (`pre`) and dependency (`dep`) edges, and its real ABC
//! byte sizes (`size` = unit/`library.swf` ABC length, `optimizedsize`
//! = the single-script merge size the CLI report path records — see
//! the caveat on [`WhyLinkedEntry::optimized_size`]). A finished SWF
//! cannot supply this after the fact: PostLink merges per-script ABCs
//! into per-frame blobs (`crate::postlink`), so per-unit ownership and
//! pull chains are only recorded here, before merging.
//!
//! Roots: with no roots supplied, a script is a root when no other
//! included script pulls it (in-degree zero over the script graph);
//! a component left over (a pure prerequisite cycle) takes its
//! lexicographically smallest script as a fallback root so every
//! included unit still names a pulling root. Supplied roots resolve
//! by script name or by any def the script owns (`:`/`.` folded, with
//! the unique-simple-name fallback the emission graph uses); units no
//! supplied root reaches are reported as `unreachable` rather than
//! given an invented chain.
//!
//! Attribution: per root, `size` sums every reachable script (a script
//! shared by two roots counts under both — the reachability total),
//! while `exclusive_size` sums only scripts that root alone reaches;
//! per package, scripts group by the package of their first def.
//! Chains are shortest (BFS) with neighbours consumed in script-name
//! order, so the rendering is deterministic.

use std::collections::HashSet;

use super::{LinkReport, ReportScript};

mod graph;
mod render;

pub use render::render_why_linked;

use graph::{Graph, chains_from, folded, resolve_root, simple};

/// One step of a pull chain: the script reached, and the def id by
/// which the previous step pulled it (`None` on the root step).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyStep {
    /// Script name (`ReportScript.name`).
    pub script: String,
    /// Recorded `pre`/`dep` id that pulled this step in.
    pub via_def: Option<String>,
}

/// Why-linked attribution for one included script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedEntry {
    /// Script name (`ReportScript.name`).
    pub name: String,
    /// Definitions the script owns (sorted, deduped).
    pub defs: Vec<String>,
    /// `ReportScript.size`: real ABC length in bytes.
    pub size: u64,
    /// `ReportScript.optimized_size`: per-script single-merge size.
    /// Sums of this field are an attribution estimate, not the final
    /// SWF size: the frame merge deduplicates pools across scripts.
    pub optimized_size: u64,
    /// `size` as permille of the report total (0 when the total is 0).
    pub share_permille: u64,
    /// Pulling root script names, sorted. Empty only for units no
    /// supplied root reaches (see [`WhyLinkedReport::unreachable`]).
    pub roots: Vec<String>,
    /// One shortest chain per entry of `roots` (same order): script
    /// names from the root to this script, the last step being this
    /// script itself.
    pub chains: Vec<Vec<WhyStep>>,
    /// Direct pullers: included scripts with a `pre`/`dep` edge to a
    /// def this script owns (sorted, self excluded).
    pub pulled_by: Vec<String>,
}

/// Size attribution for one pulling root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedRoot {
    /// Root script name.
    pub root: String,
    /// Included scripts reachable from this root (root included).
    pub scripts: usize,
    /// Sum of `size` over every reachable script; shared scripts count
    /// under each root that reaches them.
    pub size: u64,
    /// Sum of `optimized_size` over every reachable script (see the
    /// caveat on [`WhyLinkedEntry::optimized_size`]).
    pub optimized_size: u64,
    /// Sum of `size` over scripts only this root reaches.
    pub exclusive_size: u64,
}

/// Per-package size rollup over the included scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedPackage {
    /// Package of the script's first (sorted) def — the prefix before
    /// the last `.`/`:` separator, `:` folded to `.`. Empty string is
    /// the default package (bare defs, or a script with no defs).
    pub package: String,
    /// Included scripts grouped under this package.
    pub scripts: usize,
    /// Sum of `size` over those scripts.
    pub size: u64,
    /// Sum of `optimized_size` over those scripts (same caveat as
    /// [`WhyLinkedEntry::optimized_size`]).
    pub optimized_size: u64,
}

/// Whole-report why-linked attribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WhyLinkedReport {
    /// One entry per included script, in report order (so
    /// [`Self::entry_for_def`] agrees with the graph's first-wins
    /// owner on duplicate def claims).
    pub entries: Vec<WhyLinkedEntry>,
    /// Resolved root script names, sorted.
    pub roots: Vec<String>,
    /// `true` when roots were inferred (none supplied).
    pub roots_inferred: bool,
    /// Per-root size attribution, in `roots` order.
    pub root_attribution: Vec<WhyLinkedRoot>,
    /// Per-package size rollup, sorted by package (the empty default
    /// package sorts first).
    pub packages: Vec<WhyLinkedPackage>,
    /// Sum of entry `size` over all included scripts.
    pub total_size: u64,
    /// Sum of entry `optimized_size` over all included scripts.
    pub total_optimized_size: u64,
    /// Included scripts no supplied root reaches (empty when roots
    /// were inferred, which always covers every script).
    pub unreachable: Vec<String>,
    /// Supplied root tokens that resolved to no included script/def.
    pub unknown_roots: Vec<String>,
    /// Referenced externs carried over from the report (never linked,
    /// never sized); edges to them create no entries.
    pub externals: Vec<String>,
    /// Unresolved non-externs carried over from the report.
    pub missing: Vec<String>,
}

impl WhyLinkedReport {
    /// Entry owning `def` (colon/dot folded; a bare name resolves only
    /// when exactly one entry owns a def with that simple name).
    #[must_use]
    pub fn entry_for_def(&self, def: &str) -> Option<&WhyLinkedEntry> {
        let key = folded(def);
        if let Some(entry) = self
            .entries
            .iter()
            .find(|e| e.defs.iter().any(|d| folded(d) == key))
        {
            return Some(entry);
        }
        if !def.contains(['.', ':', '$']) {
            let hits: Vec<&WhyLinkedEntry> = self
                .entries
                .iter()
                .filter(|e| e.defs.iter().any(|d| simple(d) == def))
                .collect();
            if hits.len() == 1 {
                return hits.into_iter().next();
            }
        }
        None
    }
}

/// Resolve supplied roots, or infer in-degree-zero roots (plus the
/// smallest-named unreached script per pure cycle component).
/// Returns `(root indices sorted by name, unknown tokens, inferred)`.
fn select_roots(
    graph: &Graph,
    scripts: &[ReportScript],
    names: &[String],
    roots: &[String],
) -> (Vec<usize>, Vec<String>, bool) {
    let inferred = roots.is_empty();
    let mut unknown: Vec<String> = Vec::new();
    let mut idxs: Vec<usize> = Vec::new();
    if inferred {
        idxs.extend(
            names
                .iter()
                .enumerate()
                .filter(|(index, _)| graph.parents[*index].is_empty())
                .map(|(index, _)| index),
        );
        loop {
            let reached: HashSet<usize> = idxs
                .iter()
                .flat_map(|&root| {
                    chains_from(graph, names, root)
                        .into_iter()
                        .enumerate()
                        .filter_map(|(i, chain)| chain.map(|_| i))
                        .collect::<Vec<_>>()
                })
                .collect();
            let next = names
                .iter()
                .enumerate()
                .filter(|(index, _)| !reached.contains(index))
                .min_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)))
                .map(|(index, _)| index);
            match next {
                Some(index) => idxs.push(index),
                None => break,
            }
        }
    } else {
        for token in roots {
            match resolve_root(graph, scripts, token) {
                Some(index) => {
                    if !idxs.contains(&index) {
                        idxs.push(index);
                    }
                }
                None => unknown.push(token.clone()),
            }
        }
    }
    idxs.sort_by(|&a, &b| names[a].cmp(&names[b]).then(a.cmp(&b)));
    idxs.dedup();
    unknown.sort();
    unknown.dedup();
    (idxs, unknown, inferred)
}

fn sorted_ids(ids: &[String]) -> Vec<String> {
    let mut out = ids.to_vec();
    out.sort();
    out.dedup();
    out
}

/// Per-script entries plus the scripts no root reaches.
#[allow(
    clippy::too_many_arguments,
    reason = "analysis inputs threaded verbatim"
)]
fn build_entries(
    graph: &Graph,
    scripts: &[ReportScript],
    names: &[String],
    root_idxs: &[usize],
    per_root: &[Vec<Option<Vec<WhyStep>>>],
    total_size: u64,
) -> (Vec<WhyLinkedEntry>, Vec<String>) {
    let mut entries: Vec<WhyLinkedEntry> = Vec::with_capacity(scripts.len());
    let mut unreachable: Vec<String> = Vec::new();
    for (index, script) in scripts.iter().enumerate() {
        let mut entry_roots: Vec<String> = Vec::new();
        let mut entry_chains: Vec<Vec<WhyStep>> = Vec::new();
        for (pos, root) in root_idxs.iter().enumerate() {
            if let Some(Some(chain)) = per_root.get(pos).and_then(|chains| chains.get(index)) {
                entry_roots.push(names[*root].clone());
                entry_chains.push(chain.clone());
            }
        }
        if entry_roots.is_empty() {
            unreachable.push(script.name.clone());
        }
        entries.push(WhyLinkedEntry {
            name: script.name.clone(),
            defs: sorted_ids(&script.defs),
            size: script.size,
            optimized_size: script.optimized_size,
            share_permille: script
                .size
                .saturating_mul(1000)
                .checked_div(total_size)
                .unwrap_or(0),
            roots: entry_roots,
            chains: entry_chains,
            pulled_by: graph.parents[index]
                .iter()
                .map(|&p| names[p].clone())
                .collect(),
        });
    }
    unreachable.sort();
    (entries, unreachable)
}

fn build_root_attribution(
    scripts: &[ReportScript],
    names: &[String],
    root_idxs: &[usize],
    per_root: &[Vec<Option<Vec<WhyStep>>>],
) -> Vec<WhyLinkedRoot> {
    root_idxs
        .iter()
        .enumerate()
        .map(|(pos, &root)| {
            let (mut count, mut size, mut optimized, mut exclusive) = (0usize, 0u64, 0u64, 0u64);
            for (index, script) in scripts.iter().enumerate() {
                let reached = per_root[pos][index].is_some();
                if reached {
                    count += 1;
                    size = size.saturating_add(script.size);
                    optimized = optimized.saturating_add(script.optimized_size);
                }
                let sole = reached
                    && root_idxs
                        .iter()
                        .enumerate()
                        .all(|(other, _)| other == pos || per_root[other][index].is_none());
                if sole {
                    exclusive = exclusive.saturating_add(script.size);
                }
            }
            WhyLinkedRoot {
                root: names[root].clone(),
                scripts: count,
                size,
                optimized_size: optimized,
                exclusive_size: exclusive,
            }
        })
        .collect()
}

/// Package of one entry: prefix of its first (sorted) def before the
/// last `.`/`:` separator (`:` folded to `.`); bare defs and def-less
/// scripts land in the empty (default) package.
fn package_of(entry: &WhyLinkedEntry) -> String {
    entry
        .defs
        .first()
        .and_then(|def| def.rfind(['.', ':']).map(|at| def[..at].replace(':', ".")))
        .unwrap_or_default()
}

fn build_packages(entries: &[WhyLinkedEntry]) -> Vec<WhyLinkedPackage> {
    let mut by_package: std::collections::BTreeMap<String, WhyLinkedPackage> =
        std::collections::BTreeMap::new();
    for entry in entries {
        let package = package_of(entry);
        let row = by_package
            .entry(package.clone())
            .or_insert(WhyLinkedPackage {
                package,
                scripts: 0,
                size: 0,
                optimized_size: 0,
            });
        row.scripts += 1;
        row.size = row.size.saturating_add(entry.size);
        row.optimized_size = row.optimized_size.saturating_add(entry.optimized_size);
    }
    by_package.into_values().collect()
}

/// Analyse `report`: per-script pulling roots + shortest chains and
/// byte-size attribution (totals, shares, per-root reach/exclusive).
///
/// `roots` are def ids or script names; empty infers in-degree-zero
/// roots (plus a smallest-name fallback per pure cycle component).
/// Edges to defs no included script owns (externs, missing, pruned
/// dead-library ids) create no entries and carry no size.
#[must_use]
pub fn analyze_why_linked(report: &LinkReport, roots: &[String]) -> WhyLinkedReport {
    let scripts = &report.scripts;
    let names: Vec<String> = scripts.iter().map(|s| s.name.clone()).collect();
    let graph = Graph::build(scripts);
    let (root_idxs, unknown_roots, roots_inferred) = select_roots(&graph, scripts, &names, roots);
    let per_root: Vec<Vec<Option<Vec<WhyStep>>>> = root_idxs
        .iter()
        .map(|&root| chains_from(&graph, &names, root))
        .collect();
    let total_size = scripts
        .iter()
        .fold(0u64, |acc, s| acc.saturating_add(s.size));
    let total_optimized_size = scripts
        .iter()
        .fold(0u64, |acc, s| acc.saturating_add(s.optimized_size));
    let (entries, unreachable) =
        build_entries(&graph, scripts, &names, &root_idxs, &per_root, total_size);
    let root_attribution = build_root_attribution(scripts, &names, &root_idxs, &per_root);
    let packages = build_packages(&entries);
    WhyLinkedReport {
        entries,
        roots: root_idxs.iter().map(|&i| names[i].clone()).collect(),
        roots_inferred,
        root_attribution,
        packages,
        total_size,
        total_optimized_size,
        unreachable,
        unknown_roots,
        externals: sorted_ids(&report.externals),
        missing: sorted_ids(&report.missing),
    }
}
