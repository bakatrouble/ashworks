//! SWC-side reachability and manifest lookups for the styles body.
//!
//! [`reachable`] walks the linked SWCs' catalog dependencies from the compiled
//! units' references (every dependency kind, like the linker's traverse); the
//! styles body keeps only the type selectors whose class it reaches.
//! [`manifest`] maps `(namespace uri, name)` to the qualified class, as the
//! SWC catalogs' component entries do.

use std::collections::{HashMap, HashSet};

use crate::SwcLibpath;

/// `(namespace uri, local name)` → dotted qualified class, over every loaded
/// SWC. First entry wins, with SWCs and entries sorted for determinism.
pub(super) fn manifest(swc: &SwcLibpath) -> HashMap<(String, String), String> {
    let mut map = HashMap::new();
    for location in swc.locations() {
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        let mut components: Vec<_> = cached.catalog.components.values().collect();
        components.sort_by(|a, b| a.class_name.cmp(&b.class_name));
        for component in components {
            if let (Some(uri), Some(name)) = (&component.uri, &component.name) {
                map.entry((uri.clone(), name.clone()))
                    .or_insert_with(|| component.class_name.replace(':', "."));
            }
        }
    }
    map
}

/// Whether the SWC at `location` defines at least one reachable name: an
/// unlinked library contributes no stylesheet blocks.
pub(super) fn swc_linked(swc: &SwcLibpath, location: &str, reachable: &HashSet<String>) -> bool {
    let Some(cached) = swc.cache_location(location) else {
        return false;
    };
    cached
        .catalog
        .libraries
        .values()
        .flat_map(|library| library.scripts.iter())
        .flat_map(|script| script.defs.iter())
        .any(|def| reachable.contains(&def.replace(':', ".")))
}

/// Dotted names of every definition the walk reaches from `roots`.
pub(super) fn reachable(swc: &SwcLibpath, roots: impl Iterator<Item = String>) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut visited_scripts: HashSet<(String, String, String)> = HashSet::new();
    let mut queue: Vec<String> = roots.collect();
    while let Some(def) = queue.pop() {
        let dotted = def.replace(':', ".");
        if seen.contains(&dotted) {
            continue;
        }
        // Local or unknown names have no SWC owner: nothing to walk.
        let Some(owner) = swc.lookup_def(&def) else {
            continue;
        };
        seen.insert(dotted);
        let script_key = (
            owner.swc_location.clone(),
            owner.library_path.clone(),
            owner.script_name.clone(),
        );
        if !visited_scripts.insert(script_key) {
            continue;
        }
        let Some(cached) = swc.cache_location(&owner.swc_location) else {
            continue;
        };
        let Some(library) = cached.catalog.libraries.get(&owner.library_path) else {
            continue;
        };
        let Some(script) = library.scripts.iter().find(|s| s.name == owner.script_name) else {
            continue;
        };
        for def in &script.defs {
            seen.insert(def.replace(':', "."));
        }
        queue.extend(script.deps.iter().map(|dep| dep.id.clone()));
    }
    seen
}
