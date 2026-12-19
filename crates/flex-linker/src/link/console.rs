//! `LinkerAPI.linkConsole` / `ConsoleApplication.generate` faithful ABC list.
//!
//! Java map (all in `modules/compiler/src/java/flex2/linker/`):
//!
//! - `LinkerAPI.linkConsole(units, postLink, configuration)` (`LinkerAPI.java:99-122`)
//!   constructs a `ConsoleApplication` and calls `generate(units)`.
//! - `ConsoleApplication.generate` (`ConsoleApplication.java:61-71`) builds the
//!   dependency graph (`extractCompilationUnitInfo`, `:73-120`), exports it via
//!   `Algorithms.topologicalSort` (`exportDependencies`, `:122-147`) and fails
//!   on a nonzero error count.
//! - `extractCompilationUnitInfo` keys vertices by `Source.getName()`:
//!   `dependencies.put(path, unit)` overwrites on duplicate paths while
//!   `addVertex` adds a vertex only once (`ConsoleApplication.java:78-95`).
//!   QName → path mappings are overwritten too (`:91-94`). Inheritance edges
//!   use only `QName` names, skip self-edges and duplicates, and add a
//!   predecessor edge (`DependencyGraph.addDependency`, `:110-127`).
//! - `Algorithms.topologicalSort` (`Algorithms.java:48-94`) visits indegree-zero
//!   vertices in insertion order; a cycle leaves its vertices unvisited
//!   (truncation, not an error). `exportDependencies` appends `main` last
//!   (`ConsoleApplication.java:146`).
//!
//! `Source.isInternal()` is modelled by the `internal:` path prefix, and the
//! port's synthetic version stamp is skipped exactly as in the other link
//! paths (`framework/types.rs:19`); Java has no stamp unit.

use std::collections::{HashMap, HashSet, VecDeque};

use super::types::{LinkError, LinkUnit, minimal_abc_bytes};

/// `ConsoleApplication.generate` → the ordered ABC list (`main` last).
pub fn link_console(units: &[LinkUnit]) -> Result<Vec<Vec<u8>>, LinkError> {
    // `extractCompilationUnitInfo`: path -> last unit at that path wins;
    // vertices are inserted once, in first-seen order (`Vertex.id`).
    let mut by_path: HashMap<&str, &LinkUnit> = HashMap::new();
    let mut paths: Vec<&str> = Vec::new();
    let mut qnames: HashMap<&str, &str> = HashMap::new();
    for unit in units {
        let path = unit.name.as_str();
        if by_path.insert(path, unit).is_some() {
            // already a vertex — no new `Vertex` in Java.
        } else {
            paths.push(path);
        }
        // `qnames.put` overwrites: last unit defining a QName wins.
        for def in &unit.definitions {
            qnames.insert(def.as_str(), path);
        }
    }
    let index: HashMap<&str, usize> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| (*path, i))
        .collect();

    // `preds[i]` = source vertices of incident edges (Java `Vertex.predecessors`,
    // a `HashSet` — one edge per (tail, head) pair thanks to
    // `dependencyExists`). `succs[i]` = heads in `ArrayList` insertion order.
    let mut preds: Vec<HashSet<usize>> = vec![HashSet::new(); paths.len()];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); paths.len()];
    for unit in units {
        let head = unit.name.as_str();
        let Some(&head_index) = index.get(head) else {
            continue;
        };
        for name in &unit.inherits {
            // Java only adds edges for `QName` names (`instanceof QName`);
            // the port's `inherits` entries are already qualified names.
            let dotted = name.dotted().to_string();
            let colon = name.colon().to_string();
            let Some(&tail_path) = qnames
                .get(dotted.as_str())
                .or_else(|| qnames.get(colon.as_str()))
            else {
                continue;
            };
            let Some(&tail_index) = index.get(tail_path) else {
                continue;
            };
            if tail_index == head_index || !preds[head_index].insert(tail_index) {
                // `!head.equals(tail)` and `!dependencyExists(head, tail)`.
                continue;
            }
            succs[tail_index].push(head_index);
        }
    }

    // `Algorithms.topologicalSort`: queue all indegree-zero vertices by id.
    let mut indegree: Vec<usize> = preds.iter().map(HashSet::len).collect();
    let mut queue: VecDeque<usize> = (0..paths.len()).filter(|&i| indegree[i] == 0).collect();
    let mut abcs: Vec<Vec<u8>> = Vec::new();
    let mut main: Option<Vec<u8>> = None;
    while let Some(i) = queue.pop_front() {
        let unit = by_path[paths[i]];
        // `if (!u.getSource().isInternal())` — internal units never export.
        if !unit.name.starts_with("internal:")
            && !crate::is_version_stamp(&unit.name, &unit.definitions)
        {
            let abc = if unit.abc.is_empty() {
                minimal_abc_bytes()
            } else {
                unit.abc.clone()
            };
            if unit.is_root {
                main = Some(abc);
            } else {
                abcs.push(abc);
            }
        }
        for &head in &succs[i] {
            indegree[head] -= 1;
            if indegree[head] == 0 {
                queue.push_back(head);
            }
        }
    }
    // Cycle-stuck vertices are never visited, exactly like Java.
    if let Some(abc) = main {
        abcs.push(abc);
    }
    Ok(abcs)
}
