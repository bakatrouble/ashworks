#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips/depths from user-space units; canvas-bounded so the casts cannot overflow"
)]

//! Masked-node lowering: mask content placement with clip depth,
//! `MaskFilter` deferral for masked groups/leaves, and the
//! shared-child filter hoist (Java `FXG2SWFTranscoder.group`
//! `:454-519`, `mask` `:532-614`, leaf deferral in
//! `graphicContentNodes` `:363-402`). Alpha/luminosity masks
//! need Flex advanced-graphics AS3 symbols and gate loudly
//! (mask not emitted, children carry on directly).

use super::super::classify::{FxgGate, parse_f32};
use super::super::filters::leaf_filters;
use super::super::tree::FxgNode;
use super::leaf::placed;
use super::node::{emit_leaf_inner, emit_node};
use super::state::{FxgCx, Stage};
use super::transform::Transform;
use super::{FxgGroup, FxgPiece, FxgScalingGrid, FxgTarget};
use std::collections::HashMap;

/// The node's `<mask>` child, when present.
pub(super) fn mask_child(node: &FxgNode) -> Option<&FxgNode> {
    node.children.iter().find(|c| c.name == "mask")
}

/// The mask's effective clip content: the first `MaskingNode`
/// child (Java `MaskPropertyNode.addChild`: `GroupNode` or a
/// `PlaceObjectNode` definition instance). `None` when an
/// instance precedes any `Group`, or no masking child exists.
pub(super) fn effective_mask<'a>(
    mask: &'a FxgNode,
    defs: &HashMap<String, Vec<FxgNode>>,
) -> Option<&'a FxgNode> {
    mask.children
        .iter()
        .find(|c| c.name == "Group" || defs.contains_key(c.name.as_str()))
        .filter(|c| c.name == "Group")
}

/// Non-clip mask children, forwarded to the masked node as
/// plain children (Java `MaskPropertyNode.addChild` else-arm →
/// `DelegateNode.addChild` to the parent).
pub(super) fn forwarded_children<'a>(
    mask: &'a FxgNode,
    defs: &HashMap<String, Vec<FxgNode>>,
) -> Vec<&'a FxgNode> {
    let effective = effective_mask(mask, defs);
    mask.children
        .iter()
        .filter(|c| effective.is_none_or(|e| !std::ptr::eq(*c, e)))
        .collect()
}

/// Whether the mask can lower as a SWF clip subtree. Gates
/// alpha/luminosity (advanced-graphics AS3 symbols unmodeled)
/// and definition-instance masks (no single placement to clip
/// in the inline-instance lowering); other non-`Group` content
/// simply forwards (see `forwarded_children`).
pub(super) fn mask_usable(
    masked: &FxgNode,
    mask: &FxgNode,
    defs: &HashMap<String, Vec<FxgNode>>,
    gates: &mut Vec<FxgGate>,
) -> bool {
    if let Some(mt) = masked.attr("maskType")
        && mt != "clip"
    {
        gates.push(FxgGate {
            element: "mask",
            reason: "alpha/luminosity masks need Flex advanced-graphics symbols; mask not emitted",
        });
        return false;
    }
    if effective_mask(mask, defs).is_none()
        && mask
            .children
            .first()
            .is_some_and(|c| defs.contains_key(c.name.as_str()))
    {
        gates.push(FxgGate {
            element: "mask",
            reason: "definition-instance mask clip is not emitted; instance placed unclipped",
        });
        return false;
    }
    effective_mask(mask, defs).is_some()
}

/// Emit mask content into `stage` and set its placement's clip
/// depth (`depth + clip_count`, Java `mask()` `:584-610`:
/// `GroupNode` `:587-591` and root `GraphicNode` `:593-597` use
/// `depthCounter + children.size()`; leaf else-branch `:599-603`
/// uses `po3.depth + 1` regardless of leaf fill/stroke/filter
/// children — callers pass the count). Returns false when
/// `mask_usable` already gated (nothing emitted). Mask content
/// inherits no alpha (parent context copies only grid/maskType).
#[allow(
    clippy::too_many_arguments,
    reason = "mask emission inputs mirror emit_node's context chain"
)]
pub(super) fn emit_mask_into(
    group: &FxgNode,
    parent: &Transform,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<FxgScalingGrid>,
    clip_count: usize,
) -> Result<bool, String> {
    if group.name != "Group" {
        return Ok(false);
    }
    let before = stage.placements.len();
    let prev_in_mask = cx.in_mask;
    cx.in_mask = true;
    let result = emit_node(group, parent, 1.0, defs, cx, stage, nest, grid, false);
    cx.in_mask = prev_in_mask;
    result?;
    if stage.placements.len() == before + 1 {
        let place = &mut stage.placements[before];
        let extra = u16::try_from(clip_count).unwrap_or(u16::MAX);
        place.clip_depth = Some(place.depth.saturating_add(extra));
    }
    Ok(true)
}

/// Wrap a stage's placements in a `MaskFilter` group placed into
/// `stage` with the deferred filter list (fresh identity
/// context, Java `placeObject(sprite, gc)` `:515-518`).
pub(super) fn wrap_stage_filters(
    wrap: Stage,
    filters: Option<Vec<swf::Filter>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
) {
    let index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: wrap.placements,
        scaling_grid: None,
    });
    cx.order.push(FxgPiece::Group(index));
    stage.push_placed(
        FxgTarget::Group(index),
        swf::Matrix::default(),
        None,
        filters,
    );
}

/// Lower one leaf element: masked leaves defer via
/// `emit_leaf_with_mask`; plain leaves carry filters directly
/// (unless hoisted by a masked ancestor group).
#[allow(
    clippy::too_many_arguments,
    reason = "leaf emit inputs mirror the graphic-context chain"
)]
pub(super) fn emit_leaf(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<super::FxgScalingGrid>,
) -> Result<(), String> {
    if mask_child(node).is_some() {
        return emit_leaf_with_mask(node, parent, parent_alpha, defs, cx, stage, nest, grid);
    }
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let invisible = node.attr("visible") == Some("false");
    let filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(node, &mut cx.gates)
    };
    emit_leaf_inner(node, &t, parent_alpha, cx, stage, grid, invisible, filters)
}

/// Leaf with a `<mask>` child (Java `graphicContentNodes`
/// `:363-402`): mask content first (clip depth = leaf depth + 1),
/// then the leaf itself — into a `MaskFilter` wrap stage when the
/// leaf carries filters (deferred past the mask), else the
/// caller's stage with filters riding the leaf placement.
#[allow(
    clippy::too_many_arguments,
    reason = "masked-leaf emit inputs mirror emit_leaf's context"
)]
pub(super) fn emit_leaf_with_mask(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<FxgScalingGrid>,
) -> Result<(), String> {
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let invisible = node.attr("visible") == Some("false");
    let filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(node, &mut cx.gates)
    };
    let Some(mask) = mask_child(node) else {
        return Ok(());
    };
    let mask_ok = mask_usable(node, mask, defs, &mut cx.gates);
    let mut wrap = Stage::default();
    let deferred = mask_ok && filters.is_some();
    let target: &mut Stage = if deferred { &mut wrap } else { &mut *stage };
    // Forwarded mask children land on the leaf's child list,
    // which leaf emission ignores (Java same).
    if mask_ok && let Some(group) = effective_mask(mask, defs) {
        emit_mask_into(group, &t, defs, cx, target, nest + 1, grid, 1)?;
    }
    let inner_filters = if mask_ok { None } else { filters.clone() };
    let result = emit_leaf_inner(
        node,
        &t,
        parent_alpha,
        cx,
        target,
        grid,
        invisible,
        inner_filters,
    );
    if deferred {
        wrap_stage_filters(wrap, filters, cx, stage);
    }
    result
}

/// Group content children with forwarded mask children spliced
/// at the `<mask>` position; `filters` consumed by the caller.
fn group_content<'a>(node: &'a FxgNode, forwarded: &[&'a FxgNode]) -> Vec<&'a FxgNode> {
    let mut content = Vec::new();
    for child in &node.children {
        match child.name.as_str() {
            "mask" => content.extend(forwarded.iter().copied()),
            "filters" => {}
            _ => content.push(child),
        }
    }
    content
}

/// Deferral selection (`:458-495`): the group's own list, else
/// the only child's list when it is the sole content child.
fn deferred_filters(
    content: &[&FxgNode],
    own_filters: Option<&Vec<swf::Filter>>,
    cx: &mut FxgCx,
) -> Option<Vec<swf::Filter>> {
    if let Some(list) = own_filters {
        Some(list.clone())
    } else if content.len() == 1 {
        leaf_filters(content[0], &mut cx.gates)
    } else {
        None
    }
}

/// Java `group()` with a mask (`FXG2SWFTranscoder.java:454-519`):
/// the group sprite is placed with its own filters; when a mask
/// defers filters (the group's own, or a single child's hoisted
/// list — multi-child lists are distinct objects in Java's DOM
/// and never hoist), mask + children land in a `MaskFilter`
/// sprite inside the group sprite instead of the group sprite
/// directly.
#[allow(
    clippy::too_many_arguments,
    reason = "masked-group emit inputs mirror emit_group's context"
)]
pub(super) fn emit_masked_group(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<FxgScalingGrid>,
    in_definition: bool,
) -> Result<(), String> {
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    let own_grid = super::scaling_grid_of(node);
    let child_grid = if in_definition {
        None
    } else {
        own_grid.or(grid)
    };
    let own_filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(node, &mut cx.gates)
    };
    let Some(mask) = mask_child(node) else {
        return Ok(());
    };
    // Non-clip mask children forward to this group as plain
    // content at the `<mask>` position (Java `MaskPropertyNode`).
    let forwarded = forwarded_children(mask, defs);
    let content = group_content(node, &forwarded);
    let deferred = deferred_filters(&content, own_filters.as_ref(), cx);
    let hoisted = deferred.is_some() && own_filters.is_none();
    let mask_ok = mask_usable(node, mask, defs, &mut cx.gates);
    let deferred = if mask_ok { deferred } else { None };
    let identity = Transform::default();
    let mut inner = Stage::default();
    if mask_ok && let Some(group) = effective_mask(mask, defs) {
        emit_mask_into(
            group,
            &identity,
            defs,
            cx,
            &mut inner,
            nest + 1,
            child_grid,
            content.len(),
        )?;
    }
    let prev_suppress = cx.suppress_filters;
    cx.suppress_filters = prev_suppress || (hoisted && deferred.is_some());
    for child in &content {
        emit_node(
            child,
            &identity,
            1.0,
            defs,
            cx,
            &mut inner,
            nest + 1,
            child_grid,
            false,
        )?;
    }
    cx.suppress_filters = prev_suppress;
    if inner.placements.is_empty() {
        return Ok(());
    }
    let group_placements = match &deferred {
        Some(list) => {
            let filter_index = cx.groups.len();
            cx.groups.push(FxgGroup {
                placements: inner.placements,
                scaling_grid: None,
            });
            cx.order.push(FxgPiece::Group(filter_index));
            vec![placed(
                1,
                FxgTarget::Group(filter_index),
                swf::Matrix::default(),
                None,
                None,
                None,
                None,
                Some(list.clone()),
            )]
        }
        None => inner.placements,
    };
    let index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: group_placements,
        scaling_grid: own_grid,
    });
    cx.order.push(FxgPiece::Group(index));
    // Java places the group sprite with its context filters
    // before deferral (`:454`) — own filters ride here even when
    // also deferred into the MaskFilter sprite.
    let cxform =
        (node.attr("visible") == Some("false")).then(super::transform::invisible_color_transform);
    let blend = super::state::placement_blend(node, true, cx);
    stage.push_cx(
        FxgTarget::Group(index),
        &t,
        alpha,
        cxform,
        blend,
        own_filters,
    );
    Ok(())
}
