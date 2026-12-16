//! Dependency wiring helpers shared by catalog-template
//! pre-wiring (once per compile) and per-build graph assembly.

use std::collections::{HashMap, HashSet};

use super::sim::{Dep, TicketNode};

fn dotted_cow(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains(':') {
        std::borrow::Cow::Owned(name.replace(':', "."))
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

fn slot_of(cat: char) -> Option<usize> {
    match cat {
        'i' => Some(0),
        'n' => Some(1),
        's' => Some(2),
        'e' => Some(3),
        _ => None,
    }
}

/// Resolve one raw dep name under a resolver. `K` may be an owned
/// `String` (catalog template pre-wiring) or a borrowed `&str`
/// (per-build graph assembly); both use exact string identity.
pub(super) fn resolve_dep<K, S: std::hash::BuildHasher>(
    resolver: &HashMap<K, Dep>,
    watcher_defs: &HashSet<&str>,
    player_defs: &HashSet<String>,
    known_defs: &HashSet<String, S>,
    name: &str,
) -> Dep
where
    K: std::hash::Hash + Eq + std::borrow::Borrow<str>,
{
    let key = dotted_cow(name);
    if watcher_defs.contains(key.as_ref()) {
        return Dep::Watcher;
    }
    if let Some(dep) = resolver.get(key.as_ref()) {
        return *dep;
    }
    if player_defs.contains(key.as_ref()) {
        return Dep::Player;
    }
    if known_defs.contains(key.as_ref()) || known_defs.contains(&name.replace('.', ":")) {
        return Dep::External;
    }
    Dep::Unresolved
}

/// Wire one node's raw deps into its category slots (deduped by
/// target) using the given resolver and per-build name cache.
pub(super) fn wire_node_deps<K, S: std::hash::BuildHasher>(
    node: &mut TicketNode,
    resolver: &HashMap<K, Dep>,
    watcher_defs: &HashSet<&str>,
    player_defs: &HashSet<String>,
    known_defs: &HashSet<String, S>,
    resolution_cache: &mut HashMap<String, Dep>,
) where
    K: std::hash::Hash + Eq + std::borrow::Borrow<str>,
{
    let deps = std::sync::Arc::make_mut(&mut node.deps);
    for (dep_name, kinds) in node.raw_deps.iter() {
        let target = if let Some(&target) = resolution_cache.get(dep_name.as_str()) {
            target
        } else {
            let target = resolve_dep(resolver, watcher_defs, player_defs, known_defs, dep_name);
            resolution_cache.insert(dep_name.clone(), target);
            target
        };
        for cat in kinds.chars() {
            if let Some(slot) = slot_of(cat)
                && !deps[slot].contains(&target)
            {
                deps[slot].push(target);
            }
        }
    }
}

/// Rebase catalog-template node indices by the number of app nodes
/// preceding them in this build. Template wiring is catalog-local;
/// the per-build graph places catalog nodes after the app nodes.
pub(super) fn offset_catalog_deps(node: &mut TicketNode, offset: usize) {
    if offset == 0 {
        return;
    }
    let deps = std::sync::Arc::make_mut(&mut node.deps);
    for slot in deps.iter_mut() {
        for dep in slot.iter_mut() {
            if let Dep::Node(index) = dep {
                *index += offset;
            }
        }
    }
}
