//! Frame script claiming: extra-frame (`-frames.frame`) attribution and
//! the app-frame tail-append order behind the traverse visit order.

use std::collections::HashSet;

use crate::mxmlc::staging::FrameEntry;

use super::assets::AssetFrame;

/// Owning frame of a staged `DefineBinaryData` class: the frame whose
/// claim owns the framework script defining the class (loader-claimed
/// scripts on the loader frame, `-frames.frame`-claimed scripts on
/// their extra frames, everything else on the app frame — the
/// reference exports each linked script's assets on its frame,
/// `SimpleMovie.java:258-284`).
pub(crate) fn binary_asset_frame(
    framework: &[flex_linker::FrameworkScript],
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
    framework: &[flex_linker::FrameworkScript],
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
/// [`flex_linker::emission_order`]) for nodes the port's recorded
/// edges don't reach from the frame seeds.
pub(crate) fn collect_app_refs(
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
    reachable: &HashSet<String>,
    claimed_set: &HashSet<usize>,
    skip_unit_names: &HashSet<String>,
) -> Vec<flex_linker::EmitNode> {
    let mut app_refs: Vec<flex_linker::EmitNode> = Vec::new();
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
        if flex_linker::is_version_stamp(&unit.name, &unit.definitions) {
            continue;
        }
        // Unreachable units (theme style modules, unused bundles) never
        // export — reference `DependencyWalker.traverse` only visits the
        // frame classes' closure.
        if !reachable.contains(&unit.name) {
            continue;
        }
        app_refs.push(flex_linker::EmitNode::Unit(index));
    }
    for (index, _script) in framework.iter().enumerate() {
        if !claimed_set.contains(&index) {
            app_refs.push(flex_linker::EmitNode::Framework(index));
        }
    }
    app_refs
}

/// `(name, ABC bytes)` for one emission node (stub bytes for ABC-less units).
pub(crate) fn emit_node_ref<'a>(
    units: &'a [flex_linker::LinkUnit],
    framework: &'a [flex_linker::FrameworkScript],
    unit_stub: &'a [u8],
    node: flex_linker::EmitNode,
) -> (String, &'a [u8]) {
    match node {
        flex_linker::EmitNode::Unit(index) => (
            super::frame_abcs::unit_abc_name(&units[index]),
            if units[index].abc.is_empty() {
                unit_stub
            } else {
                units[index].abc.as_slice()
            },
        ),
        flex_linker::EmitNode::Framework(index) => (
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
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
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
                .filter(|def| flex_linker::is_resource_bundle_id(def))
                .cloned(),
        );
        app_seeds.extend(unit.extra_classes.iter().cloned());
    }
    (loader_seeds, app_seeds)
}
