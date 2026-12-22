//! Loader-frame claiming: the framework scripts reachable from the
//! generated loader class (`FlexMovie.prelink` frame 1 — the
//! `SystemManager` closure in the reference output). Reachability runs
//! over the scripts' catalog dependency edges (the same edges the
//! closure walker traverses, resource bundles included).

use std::collections::{HashMap, HashSet};

use swf::avm2::types::{ConstantPool, Multiname};

use super::types::FrameworkScript;
use swf::avm2::types::Index;

/// Dotted form of a catalog def id (`mx.managers:SystemManager` →
/// `mx.managers.SystemManager`; slash script names pass through).
fn dotted(def: &str) -> String {
    def.replace([':', '/'], ".")
}

/// Indices (in framework order) of the scripts reachable from `seeds`:
/// the seed defs themselves plus everything they reference, transitively
/// over ABC QName references.
#[must_use]
pub fn loader_closure_scripts(framework: &[FrameworkScript], seeds: &[String]) -> Vec<usize> {
    let mut by_def: HashMap<String, usize> = HashMap::new();
    for (index, script) in framework.iter().enumerate() {
        for def in &script.defs {
            by_def.entry(dotted(def)).or_insert(index);
        }
    }
    let mut claimed: HashSet<usize> = HashSet::new();
    let mut queue: Vec<String> = seeds.iter().map(|s| dotted(s)).collect();
    while let Some(def) = queue.pop() {
        let Some(&index) = by_def.get(&def) else {
            continue;
        };
        if !claimed.insert(index) {
            continue;
        }
        for reference in &framework[index].deps {
            let reference = dotted(reference);
            if let Some(&target) = by_def.get(&reference)
                && !claimed.contains(&target)
            {
                queue.push(reference);
            }
        }
    }
    framework
        .iter()
        .enumerate()
        .filter(|(index, _)| claimed.contains(index))
        .map(|(index, _)| index)
        .collect()
}

/// Every dotted QName named in an ABC constant pool (class, interface,
/// and member references; namespace-set shapes resolve through their
/// first packaged namespace, like the reference's trait references).
#[must_use]
pub fn referenced_qnames(abc_bytes: &[u8]) -> Vec<String> {
    let Ok(file) = swf::avm2::read::Reader::new(abc_bytes).read() else {
        return Vec::new();
    };
    let pool = &file.constant_pool;
    let mut out: Vec<String> = Vec::new();
    for multiname in &pool.multinames {
        for qname in multiname_qnames(pool, multiname) {
            if !out.contains(&qname) {
                out.push(qname);
            }
        }
    }
    out
}

fn pool_str(pool: &ConstantPool, index: Index<String>) -> Option<String> {
    let raw = pool.strings.get(index.0.checked_sub(1)? as usize)?;
    Some(String::from_utf8_lossy(raw).into_owned())
}

fn namespace_package(pool: &ConstantPool, index: u32) -> Option<String> {
    use swf::avm2::types::Namespace;
    let namespace = pool.namespaces.get(index.checked_sub(1)? as usize)?;
    let text = match namespace {
        Namespace::Namespace(name)
        | Namespace::Package(name)
        | Namespace::PackageInternal(name)
        | Namespace::Protected(name)
        | Namespace::Explicit(name)
        | Namespace::StaticProtected(name) => pool_str(pool, *name)?,
        Namespace::Private(_) => return None,
    };
    Some(text)
}

fn multiname_qnames(pool: &ConstantPool, multiname: &Multiname) -> Vec<String> {
    match multiname {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            let Some(package) = namespace_package(pool, namespace.0) else {
                return Vec::new();
            };
            let Some(name) = pool_str(pool, *name) else {
                return Vec::new();
            };
            vec![if package.is_empty() {
                name
            } else {
                format!("{package}.{name}")
            }]
        }
        Multiname::Multiname {
            namespace_set,
            name,
        } => {
            let Some(set) = pool
                .namespace_sets
                .get(namespace_set.0.checked_sub(1).unwrap_or(u32::MAX) as usize)
            else {
                return Vec::new();
            };
            let Some(name) = pool_str(pool, *name) else {
                return Vec::new();
            };
            // Every packaged namespace in the set is a candidate; the
            // caller's def index picks the one that actually resolves
            // (bare name included for the public-namespace shape).
            let mut out = vec![name.clone()];
            for namespace in set {
                if let Some(package) = namespace_package(pool, namespace.0)
                    && !package.is_empty()
                {
                    let candidate = format!("{package}.{name}");
                    if !out.contains(&candidate) {
                        out.push(candidate);
                    }
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

/// `true` when the unit defines `class` in either QName fold.
#[must_use]
pub fn unit_defines(unit: &crate::LinkUnit, class: &str) -> bool {
    let dotted = class.replace(':', ".");
    unit.definitions
        .iter()
        .any(|def| def == class || def.replace(':', ".") == dotted)
}

/// Loader-frame claims (`FlexMovie.prelink` frame 1): framework script
/// indices and unit indices reachable from the generated loader unit
/// over catalog deps (scripts) and analyzed references (units) —
/// resource-bundle units included. Both lists are in input order.
#[must_use]
pub fn loader_frame_claims(
    units: &[crate::LinkUnit],
    framework: &[FrameworkScript],
    loader_class: &str,
) -> (Vec<usize>, Vec<usize>) {
    let mut script_by_def: HashMap<String, usize> = HashMap::new();
    for (index, script) in framework.iter().enumerate() {
        for def in &script.defs {
            script_by_def.entry(dotted(def)).or_insert(index);
        }
    }
    let mut unit_by_def: HashMap<String, usize> = HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        for def in &unit.definitions {
            unit_by_def.entry(dotted(def)).or_insert(index);
        }
    }
    let mut claimed_scripts: HashSet<usize> = HashSet::new();
    let mut claimed_units: HashSet<usize> = HashSet::new();
    let mut queue: Vec<String> = vec![
        dotted(loader_class),
        // The reference generated loader implements ISWFContext
        // (PreLink codegen); ours omits it for hermetic analyzer
        // reasons, so the claim seeds it directly.
        "flashx.textLayout.compose.ISWFContext".to_string(),
    ];
    let enqueue_edges = |edges: &[String], queue: &mut Vec<String>| {
        for edge in edges {
            queue.push(dotted(edge));
        }
    };
    let enqueue_qname_edges = |edges: &[ash_ids::QName], queue: &mut Vec<String>| {
        for edge in edges {
            queue.push(edge.to_string());
        }
    };
    while let Some(def) = queue.pop() {
        if let Some(&index) = script_by_def.get(&def) {
            if claimed_scripts.insert(index) {
                enqueue_edges(&framework[index].deps, &mut queue);
            }
            continue;
        }
        if let Some(&index) = unit_by_def.get(&def)
            && claimed_units.insert(index)
        {
            let unit = &units[index];
            enqueue_qname_edges(&unit.references, &mut queue);
            enqueue_qname_edges(&unit.inherits, &mut queue);
            if !unit.abc.is_empty() {
                // ABC refs complement the analyzed references (the
                // unit's own imports may only partially survive
                // analysis); candidates resolve via the def maps.
                queue.extend(referenced_qnames(&unit.abc));
            }
        }
    }
    let scripts = framework
        .iter()
        .enumerate()
        .filter(|(index, _)| claimed_scripts.contains(index))
        .map(|(index, _)| index)
        .collect();
    let claimed = units
        .iter()
        .enumerate()
        .filter(|(index, _)| claimed_units.contains(index))
        .map(|(index, _)| index)
        .collect();
    (scripts, claimed)
}
