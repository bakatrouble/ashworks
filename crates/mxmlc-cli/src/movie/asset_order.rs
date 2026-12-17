//! Staged-asset define/export order: the reference exports each
//! frame's units in `DependencyWalker` visit order
//! (`FlexMovie.java:219-229` reaches `SimpleMovie.exportUnitOnFrame`,
//! `SimpleMovie.java:258-284`) and `Frame.addExport` appends named
//! tags in that visit order (`Frame.java:115-123`), which
//! `MovieEncoder` then defines (`MovieEncoder.java:139-143`).
//! [`super::assets::stage_movie_assets`] therefore stable-sorts the
//! staged assets by owning frame, then by owning-unit position in
//! the recorded-order walk ([`flex_linker::emission_order`]).
//! Define/export order is not runtime-observable (ids bind, the
//! comparator masks define runs and `SymbolClass` entries), so
//! the recorded walk replaces the reference's Java-bucket order.
//! Assets whose owning unit the walk never reaches (or that no
//! unit/script defines) keep their staged slot at the tail —
//! membership never depends on the walk.

use std::collections::HashMap;

use super::assets::AssetFrame;
use super::frame_claims::frame_seeds;

/// Owning node of `class_name`: the first unit defining it (any
/// QName fold), else the first framework script defining it.
fn def_owner(
    class_name: &str,
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
) -> Option<flex_linker::EmitNode> {
    let dotted = class_name.replace(':', ".");
    let matches = |def: &String| def.as_str() == class_name || def.replace(':', ".") == dotted;
    for (index, unit) in units.iter().enumerate() {
        if unit.definitions.iter().any(&matches) {
            return Some(flex_linker::EmitNode::Unit(index));
        }
    }
    for (index, script) in framework.iter().enumerate() {
        if script.defs.iter().any(&matches) {
            return Some(flex_linker::EmitNode::Framework(index));
        }
    }
    None
}

/// Stable-sort `assets` by (owning frame slot, recorded-order
/// walker position of the owning unit). Frame slots come first so
/// the per-frame partitioning (`AssetFrame`) is preserved exactly;
/// unknown owners sort last, keeping staged order among themselves.
pub(crate) fn sort_staged_assets_by_walker(
    assets: &mut [(flex_linker::EmbedAsset, AssetFrame)],
    units: &[flex_linker::LinkUnit],
    framework: &[flex_linker::FrameworkScript],
    bootstrap: &flex_linker::FlexBootstrap,
    loader_scripts: &[usize],
    loader_units: &[usize],
) {
    let (loader_seeds, app_seeds) = frame_seeds(
        units,
        framework,
        bootstrap.loader_class.as_deref(),
        loader_scripts,
        loader_units,
    );
    let (loader_order, app_order) =
        flex_linker::emission_order(units, framework, &loader_seeds, &app_seeds);
    let mut positions: HashMap<flex_linker::EmitNode, usize> = HashMap::new();
    for (at, node) in loader_order.iter().chain(&app_order).enumerate() {
        positions.entry(*node).or_insert(at);
    }
    let has_loader = bootstrap.loader_class.is_some();
    let mut owners: HashMap<String, usize> = HashMap::new();
    let mut owner_pos = |class_name: &str| {
        *owners.entry(class_name.to_string()).or_insert_with(|| {
            def_owner(class_name, units, framework)
                .and_then(|node| positions.get(&node).copied())
                .unwrap_or(usize::MAX)
        })
    };
    assets.sort_by_key(|(asset, frame)| (frame.slot(has_loader), owner_pos(&asset.class_name)));
}
