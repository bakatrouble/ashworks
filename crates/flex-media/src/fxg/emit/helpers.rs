//! FXG emit helpers: mask pre-passes and text sprite placement,
//! split from `emit::node` for the layout line cap.

use super::super::blend::blend_mode;
use super::super::tree::FxgNode;
use super::node::emit_node;
use super::state::{FxgCx, Stage};
use super::transform::Transform;
use super::{FxgGroup, FxgPiece, FxgTarget};
use std::collections::HashMap;

/// Java `graphicContentNode` processes a leaf mask before the leaf
/// itself (`FXG2SWFTranscoder.java:366-389`) and `mask` marks the
/// mask's last placement as the clip boundary (`:582-611`).
#[allow(
    clippy::too_many_arguments,
    reason = "per-leaf emit context mirrors emit_leaf"
)]
pub(super) fn emit_leaf_mask(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
) -> Result<(), String> {
    let Some(mask) = node.children.iter().find(|c| c.name == "mask") else {
        return Ok(());
    };
    let before = stage.placements.len();
    for m in &mask.children {
        emit_node(m, parent, parent_alpha, defs, cx, stage, nest + 1)?;
    }
    let placed = stage.placements.len() - before;
    if placed > 0
        && let Some(last) = stage.placements.get_mut(before + placed - 1)
    {
        last.clip_depth = Some(last.depth + 1);
        if node.attr("maskType") == Some("alpha") {
            last.is_bitmap_cached = Some(true);
        }
    }
    Ok(())
}

/// Emit the mask art of a Group before its children (Java
/// `FXG2SWFTranscoder.group`:457-504). Returns how many placements
/// the mask contributed; their last one carries the clip depth.
pub(super) fn emit_group_mask(
    node: &FxgNode,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    inner: &mut Stage,
    nest: u8,
) -> Result<usize, String> {
    let identity = Transform::default();
    let mut count = 0;
    for child in &node.children {
        if child.name == "mask" {
            for m in &child.children {
                emit_node(m, &identity, 1.0, defs, cx, inner, nest + 1)?;
                count += 1;
            }
        } else {
            emit_node(child, &identity, 1.0, defs, cx, inner, nest + 1)?;
        }
    }
    Ok(count)
}

/// RichText/TextGraphic keep only an empty frameless sprite in SWF;
/// the AS3 wrapper (`super::super::text`) is the caller's concern.
pub(super) fn emit_text_node(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    cx: &mut FxgCx,
    stage: &mut Stage,
) -> Result<(), String> {
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let index = cx.groups.len();
    cx.groups.push(FxgGroup::default());
    cx.order.push(FxgPiece::Group(index));
    stage.push(
        FxgTarget::Group(index),
        &t,
        parent_alpha,
        None,
        blend_mode(node, false),
        None,
        None,
    );
    Ok(())
}
