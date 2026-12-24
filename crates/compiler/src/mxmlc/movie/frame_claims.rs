//! Frame script claiming: extra-frame (`-frames.frame`) attribution and
//! the app-frame tail-append order behind the traverse visit order.

use std::collections::{HashMap, HashSet};

use crate::mxmlc::staging::FrameEntry;

use super::assets::AssetFrame;

/// Owning frame of a staged `DefineBinaryData` class: the frame whose
/// claim owns the framework script defining the class (loader-claimed
/// scripts on the loader frame, `-frames.frame`-claimed scripts on
/// their extra frames, everything else on the app frame — the
/// reference exports each linked script's assets on its frame,
/// `SimpleMovie.java:258-284`).
pub(crate) fn binary_asset_frame(
    framework: &[ash_linker::FrameworkScript],
    class: &str,
    loader_scripts: &HashSet<usize>,
    extra_claimed: &[Vec<usize>],
) -> AssetFrame {
    let dotted = class.replace(':', ".");
    for (index, script) in framework.iter().enumerate() {
        if script
            .defs
            .iter()
            .any(|def| def.replace(':', ".") == dotted)
        {
            if loader_scripts.contains(&index) {
                return AssetFrame::Loader;
            }
            if let Some(slot) = extra_claimed.iter().position(|v| v.contains(&index)) {
                return AssetFrame::Extra(slot);
            }
            return AssetFrame::App;
        }
    }
    AssetFrame::App
}

/// Script indices claimed by each extra frame, seeded with prior claims.
pub(crate) fn claim_frame_scripts(
    framework: &[ash_linker::FrameworkScript],
    extra_frames: &[FrameEntry],
    mut claimed_set: HashSet<usize>,
) -> (Vec<Vec<usize>>, HashSet<usize>) {
    let mut claimed: Vec<Vec<usize>> = vec![Vec::new(); extra_frames.len()];
    for (index, frame) in extra_frames.iter().enumerate() {
        for class in &frame.classes {
            let dotted = class.replace(':', ".");
            for (script_index, script) in framework.iter().enumerate() {
                if claimed_set.contains(&script_index) {
                    continue;
                }
                if script.defs.iter().any(|def| def == class || def == &dotted) {
                    claimed[index].push(script_index);
                    claimed_set.insert(script_index);
                    break;
                }
            }
        }
    }
    (claimed, claimed_set)
}

/// App-frame ABC refs in export order: reachable root units first, then
/// the rest, then unclaimed framework scripts. Used as the tail-append
/// behind the `DependencyWalker.traverse` visit order (see
/// [`ash_linker::emission_order`]) for nodes the port's recorded
/// edges don't reach from the frame seeds.
pub(crate) fn collect_app_refs(
    units: &[ash_linker::LinkUnit],
    framework: &[ash_linker::FrameworkScript],
    reachable: &HashSet<String>,
    claimed_set: &HashSet<usize>,
    skip_unit_names: &HashSet<String>,
) -> Vec<ash_linker::EmitNode> {
    let mut app_refs: Vec<ash_linker::EmitNode> = Vec::new();
    let mut roots_first: Vec<usize> = Vec::new();
    let mut rest: Vec<usize> = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        if unit.is_root {
            roots_first.push(index);
        } else {
            rest.push(index);
        }
    }
    for index in roots_first.into_iter().chain(rest) {
        let unit = &units[index];
        if unit.name.starts_with("internal:") {
            continue;
        }
        // Loader-frame units (generated loader, bundles) export on
        // frame 1, not the app frame.
        if skip_unit_names.contains(&unit.name) {
            continue;
        }
        if ash_linker::is_version_stamp(&unit.name, &unit.definitions) {
            continue;
        }
        // Unreachable units (theme style modules, unused bundles) never
        // export — reference `DependencyWalker.traverse` only visits the
        // frame classes' closure.
        if !reachable.contains(&unit.name) {
            continue;
        }
        app_refs.push(ash_linker::EmitNode::Unit(index));
    }
    for (index, _script) in framework.iter().enumerate() {
        if !claimed_set.contains(&index) {
            app_refs.push(ash_linker::EmitNode::Framework(index));
        }
    }
    app_refs
}

/// App-frame nodes in merge order before prerequisite ordering:
/// the `emission_order` visit segment (reachability- and
/// loader-skip-filtered), then the tail-append segment
/// ([`collect_app_refs`]), deduped first-wins.
pub(crate) fn collect_app_nodes(
    app_order: &[ash_linker::EmitNode],
    units: &[ash_linker::LinkUnit],
    framework: &[ash_linker::FrameworkScript],
    reachable: &HashSet<String>,
    claimed_set: &HashSet<usize>,
    skip_unit_names: &HashSet<String>,
) -> Vec<ash_linker::EmitNode> {
    let mut emitted: HashSet<ash_linker::EmitNode> = HashSet::new();
    let mut nodes: Vec<ash_linker::EmitNode> = Vec::new();
    for node in app_order {
        let keep = match node {
            ash_linker::EmitNode::Unit(index) => {
                reachable.contains(&units[*index].name)
                    && !skip_unit_names.contains(&units[*index].name)
            }
            ash_linker::EmitNode::Framework(index) => !claimed_set.contains(index),
        };
        if keep && emitted.insert(*node) {
            nodes.push(*node);
        }
    }
    for node in collect_app_refs(units, framework, reachable, claimed_set, skip_unit_names) {
        if emitted.insert(node) {
            nodes.push(node);
        }
    }
    nodes
}

/// Stable prerequisite-first ordering of merged frame nodes: walk
/// the collected visit-plus-tail sequence in order, emitting each
/// node's prerequisites (recorded `inherits` plus ABC superclass
/// names for units, catalog `pres` for framework scripts) ahead of
/// it. Nodes already prerequisite-first keep their exact order;
/// only a prerequisite sitting later in the sequence (a tail-appended
/// superclass behind its subclass) moves ahead of it — merged ABC
/// script order requires superclasses defined before subclasses,
/// while dependency edges never pull nodes forward.
pub(crate) fn prereq_first(
    nodes: Vec<ash_linker::EmitNode>,
    units: &[ash_linker::LinkUnit],
    framework: &[ash_linker::FrameworkScript],
) -> Vec<ash_linker::EmitNode> {
    fn dotted(id: &str) -> String {
        id.replace(':', ".")
    }
    let mut by_def: HashMap<String, ash_linker::EmitNode> = HashMap::new();
    let mut by_simple: HashMap<String, Vec<ash_linker::EmitNode>> = HashMap::new();
    let mut register = |node: ash_linker::EmitNode, defs: &[String]| {
        for def in defs {
            by_def.entry(dotted(def)).or_insert(node);
            let simple = def
                .rsplit(['.', ':'])
                .next()
                .unwrap_or(def.as_str())
                .to_string();
            by_simple.entry(simple).or_default().push(node);
        }
    };
    for (index, unit) in units.iter().enumerate() {
        register(ash_linker::EmitNode::Unit(index), &unit.definitions);
    }
    for (index, script) in framework.iter().enumerate() {
        register(ash_linker::EmitNode::Framework(index), &script.defs);
    }
    let resolve = |id: &str| -> Option<ash_linker::EmitNode> {
        if let Some(node) = by_def.get(&dotted(id)) {
            return Some(*node);
        }
        if !id.contains(['.', ':', '$'])
            && let Some(found) = by_simple.get(id)
            && found.len() == 1
        {
            return found.first().copied();
        }
        None
    };
    let pres_of = |node: ash_linker::EmitNode| -> Vec<String> {
        match node {
            ash_linker::EmitNode::Unit(index) => {
                let unit = &units[index];
                let mut pre: Vec<String> = unit.inherits.iter().map(ToString::to_string).collect();
                for id in ash_linker::unit_inheritance(&unit.abc) {
                    if !pre.iter().any(|p| dotted(p) == dotted(&id)) {
                        pre.push(id);
                    }
                }
                pre
            }
            ash_linker::EmitNode::Framework(index) => framework[index].pres.clone(),
        }
    };
    let in_set: HashSet<ash_linker::EmitNode> = nodes.iter().copied().collect();
    let mut visited: HashSet<ash_linker::EmitNode> = HashSet::new();
    let mut out: Vec<ash_linker::EmitNode> = Vec::with_capacity(nodes.len());
    for start in nodes {
        if visited.contains(&start) {
            continue;
        }
        let mut stack: Vec<ash_linker::EmitNode> = vec![start];
        while let Some(&current) = stack.last() {
            if visited.contains(&current) {
                stack.pop();
                continue;
            }
            let next_pre = pres_of(current)
                .iter()
                .filter_map(|p| resolve(p))
                .find(|pre| {
                    in_set.contains(pre)
                        && *pre != current
                        && !visited.contains(pre)
                        && !stack.contains(pre)
                });
            if let Some(pre) = next_pre {
                stack.push(pre);
                continue;
            }
            visited.insert(current);
            out.push(current);
            stack.pop();
        }
    }
    out
}

/// `(name, ABC bytes)` for one emission node (stub bytes for ABC-less units).
pub(crate) fn emit_node_ref<'a>(
    units: &'a [ash_linker::LinkUnit],
    framework: &'a [ash_linker::FrameworkScript],
    unit_stub: &'a [u8],
    node: ash_linker::EmitNode,
) -> (String, &'a [u8]) {
    match node {
        ash_linker::EmitNode::Unit(index) => (
            super::frame_abcs::unit_abc_name(&units[index]),
            if units[index].abc.is_empty() {
                unit_stub
            } else {
                units[index].abc.as_slice()
            },
        ),
        ash_linker::EmitNode::Framework(index) => (
            framework[index].script_name.clone(),
            framework[index].abc.as_slice(),
        ),
    }
}

/// Frame seeds mirroring `FlexMovie.buildFrames`: `[frameClass,
/// unit.resourceBundles, unit.extraClasses]`, loader chain first.
/// Referenced (not defined) bundle defs are NOT seeds — they enter via
/// the dependency queue (`en_US$core_properties` at position 42).
#[must_use]
pub fn frame_seeds(
    units: &[ash_linker::LinkUnit],
    framework: &[ash_linker::FrameworkScript],
    loader_class: Option<&str>,
    loader_scripts: &[usize],
    loader_units: &[usize],
) -> (Vec<String>, Vec<String>) {
    let mut loader_seeds: Vec<String> = Vec::new();
    if let Some(loader) = loader_class {
        // The reference generated loader implements ISWFContext as its
        // first prerequisite (PreLink codegen); ours omits it for
        // hermetic analyzer reasons, so seed the claimed script first
        // to keep its visit position (mirrors `loader_frame_claims`).
        let iswf_claimed = loader_scripts.iter().any(|&index| {
            framework[index]
                .defs
                .iter()
                .any(|def| def.replace(':', ".") == "flashx.textLayout.compose.ISWFContext")
        });
        if iswf_claimed {
            loader_seeds.push("flashx.textLayout.compose.ISWFContext".to_string());
        }
        loader_seeds.push(loader.to_string());
        for &index in loader_units {
            loader_seeds.extend(units[index].extra_classes.iter().cloned());
        }
    }
    let mut app_seeds: Vec<String> = Vec::new();
    for unit in units.iter().filter(|u| u.is_root) {
        app_seeds.extend(unit.definitions.iter().cloned());
        app_seeds.extend(
            unit.definitions
                .iter()
                .filter(|def| ash_linker::is_resource_bundle_id(def))
                .cloned(),
        );
        app_seeds.extend(unit.extra_classes.iter().cloned());
    }
    (loader_seeds, app_seeds)
}
