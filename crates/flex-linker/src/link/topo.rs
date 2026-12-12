//! `link::topo`: split from `link.rs`.
use super::emit::link_with_assets;
use super::types::{LinkConfig, LinkError, LinkUnit, PostLink, minimal_abc_bytes};
use std::collections::{HashMap, HashSet, VecDeque};

/// Topological order over `inherits` edges between in-set units (Kahn;
/// mirrors `Algorithms.topologicalSort` on the inheritance graph).
/// Internal units (`internal:` prefix, mirrors `Source.isInternal()`) are
/// skipped for emission but still satisfy references.
pub(super) fn topo_order<'u>(units: &[&'u LinkUnit]) -> Result<Vec<&'u LinkUnit>, LinkError> {
    // def → provider index (first wins, mirrors SWC/classpath order).
    let mut def_provider: HashMap<&str, usize> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        for d in &u.definitions {
            def_provider.entry(d.as_str()).or_insert(i);
        }
    }
    let n = units.len();
    let mut indegree = vec![0usize; n];
    let mut dependants: Vec<Vec<usize>> = vec![Vec::new(); n];
    // Edge provider → dependant for each inherits entry resolving in-set.
    for (i, u) in units.iter().enumerate() {
        let mut seen = HashSet::new();
        for dep in &u.inherits {
            if let Some(&p) = def_provider.get(dep.as_str())
                && p != i
                && seen.insert(p)
            {
                indegree[i] += 1;
                dependants[p].push(i);
            }
        }
    }
    let mut queue: VecDeque<usize> = indegree
        .iter()
        .enumerate()
        .filter(|&(_, &d)| d == 0)
        .map(|(i, _)| i)
        .collect();
    let mut order = Vec::with_capacity(n);
    while let Some(i) = queue.pop_front() {
        order.push(i);
        for &j in &dependants[i] {
            indegree[j] -= 1;
            if indegree[j] == 0 {
                queue.push_back(j);
            }
        }
    }
    if order.len() != n {
        let stuck: Vec<&str> = indegree
            .iter()
            .enumerate()
            .filter(|&(_, &d)| d > 0)
            .map(|(i, _)| units[i].name.as_str())
            .collect();
        return Err(LinkError::Cycle(stuck.join(", ")));
    }
    Ok(order.into_iter().map(|i| units[i]).collect())
}

/// Check every `references` entry resolves to an in-set def, a linked
/// framework def, or the SWC group (mirrors the `FlexMovie` unresolved loop;
/// externs are modelled by passing `externs` — anything listed there is
/// accepted without a provider).
#[must_use]
pub fn unresolved_symbols<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
) -> Vec<String> {
    unresolved_symbols_with_framework(units, &[], swc, externs)
}

/// [`unresolved_symbols`] plus framework-script definitions: references
/// satisfied by linked framework ABCs are defined, never unresolved.
#[must_use]
pub fn unresolved_symbols_with_framework<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    framework: &[crate::FrameworkScript],
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
) -> Vec<String> {
    let mut defined: HashSet<&str> = HashSet::new();
    for u in units {
        for d in &u.definitions {
            defined.insert(d.as_str());
        }
    }
    for script in framework {
        for d in &script.defs {
            defined.insert(d.as_str());
        }
    }
    // Both folds: catalog ids are colon-form, units may carry dot-form.
    let mut defined_folded: HashSet<String> = defined.iter().map(|d| d.replace(':', ".")).collect();
    defined_folded.extend(defined.iter().map(|d| d.replace('.', ":")));
    let mut out = Vec::new();
    for u in units {
        for r in &u.references {
            if defined.contains(r.as_str())
                || defined_folded.contains(r.as_str())
                || externs.contains(r.as_str())
            {
                continue;
            }
            let dotted = r.replace(':', ".");
            let hit = swc.is_some_and(|g| {
                g.lookup_def(r.as_str()).is_some() || g.lookup_def(&dotted).is_some()
            });
            if !hit && !out.iter().any(|s| s == r) {
                out.push(r.clone());
            }
        }
    }
    out
}

/// Stub link: units + config (+ optional SWC group for extern defs) → SWF
/// bytes. Single frame; `DoABC2` per non-internal unit in topo order;
/// `SymbolClass` binds the root class to character id 0.
///
/// Asset-free convenience wrapper over [`link_with_assets`].
pub fn link<S: std::hash::BuildHasher>(
    units: &[LinkUnit],
    config: &LinkConfig,
    swc: Option<&flex_swc::SwcGroup>,
    externs: &HashSet<String, S>,
    post_link: Option<&dyn PostLink>,
) -> Result<Vec<u8>, LinkError> {
    link_with_assets(units, config, swc, externs, post_link, &[])
}

/// Console/projector link: ABC list, main last (mirrors
/// `ConsoleApplication.generate` + `exportDependencies` topo-sort; no SWF
/// tags emitted).
pub fn link_console(units: &[LinkUnit]) -> Result<Vec<Vec<u8>>, LinkError> {
    let refs: Vec<&LinkUnit> = units.iter().collect();
    let ordered = topo_order(&refs)?;
    let mut abcs: Vec<Vec<u8>> = Vec::new();
    let mut main: Option<Vec<u8>> = None;
    for u in ordered {
        if u.name.starts_with("internal:") {
            continue;
        }
        if crate::is_version_stamp(&u.name, &u.definitions) {
            continue; // version stamping lives in ProductInfo/Metadata
        }
        let abc = if u.abc.is_empty() {
            minimal_abc_bytes()
        } else {
            u.abc.clone()
        };
        if u.is_root {
            main = Some(abc);
        } else {
            abcs.push(abc);
        }
    }
    if let Some(m) = main {
        abcs.push(m);
    }
    Ok(abcs)
}
