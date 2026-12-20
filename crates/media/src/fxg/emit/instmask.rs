//! Definition-instance mask forms (split from `mask.rs` for the
//! layout cap): instances carrying a `<mask>`, and instances as
//! mask content. Java places the definition sprite once
//! (`placeObjectInstance`, `FXG2SWFTranscoder.java:739-759`);
//! the port's inline lowering has no single placement to clip,
//! so these forms wrap the definition content in a sprite —
//! memoized per definition + grid context on `FxgCx` (fu14),
//! matching Java's reuse.

use super::super::classify::{FxgGate, parse_f32};
use super::super::filters::{has_filters, leaf_filters};
use super::super::tree::FxgNode;
use super::mask::{effective_mask, emit_mask_into, mask_child, mask_usable, wrap_stage_filters};
use super::node::emit_node;
use super::state::{FxgCx, Stage, placement_blend};
use super::transform::{Transform, leaf_color_transform};
use super::{FxgGroup, FxgPiece, FxgScalingGrid, FxgTarget};
use std::collections::HashMap;

/// Wrap definition-instance content in its own sprite. Returns
/// the group index. Repeated wraps of the same definition (in
/// the same grid context) reuse the first sprite, mirroring
/// Java's one definition sprite per definition
/// (`placeObjectInstance` `:743-752`); different grid contexts
/// build separate sprites, matching the inline path's
/// context-dependent content.
pub(super) fn wrap_instance_children(
    name: &str,
    children: &[FxgNode],
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    nest: u8,
    grid: Option<FxgScalingGrid>,
) -> Result<usize, String> {
    // Ambient state that changes wrapped content: mask-content
    // degradation (`in_mask`) and hoisted-filter suppression
    // (`suppress_filters`) must key separately — reusing a
    // sprite built under the other context would silently
    // carry degraded/suppressed content across (fu15 audit).
    let grid_bits = match grid {
        Some(g) => format!(
            "{}:{}:{}:{}",
            g.0.to_bits(),
            g.1.to_bits(),
            g.2.to_bits(),
            g.3.to_bits()
        ),
        None => String::new(),
    };
    let key = format!(
        "{name}|{grid_bits}|{}:{}",
        u8::from(cx.in_mask),
        u8::from(cx.suppress_filters)
    );
    if let Some(index) = cx.instance_sprites.get(&key) {
        return Ok(*index);
    }
    // Java `definition()` (`:761-779`) places the single
    // definition group's children directly into the definition
    // sprite (group transform/alpha compose into their
    // contexts); unwrap that group instead of nesting a sprite.
    let (content, parent, parent_alpha, scaling_grid) = match children {
        [group] if group.name == "Group" => (
            group.children.as_slice(),
            Transform::from_attrs(&group.attrs),
            super::super::classify::parse_f32(group.attr("alpha"), 1.0),
            // Java `definition()` carries the groupDefinition's
            // scale grid onto the definition sprite (`:773-777`).
            super::scaling_grid_of(group),
        ),
        _ => (children, Transform::default(), 1.0, None),
    };
    let mut sub = Stage::default();
    for child in content {
        emit_node(
            child,
            &parent,
            parent_alpha,
            defs,
            cx,
            &mut sub,
            nest + 1,
            grid,
            true,
        )?;
    }
    let index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: sub.placements,
        scaling_grid,
    });
    cx.order.push(FxgPiece::Group(index));
    cx.instance_sprites.insert(key, index);
    Ok(index)
}

/// Instance as mask content (`mask()` `:577-580`
/// `placeObjectInstance`): wrap content in a sprite so the
/// clip lands on its single placement.
#[expect(
    clippy::too_many_arguments,
    reason = "mask-content inputs mirror emit_node's context chain"
)]
pub(super) fn emit_instance_mask_content(
    instance: &FxgNode,
    children: &[FxgNode],
    parent: &Transform,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<FxgScalingGrid>,
) -> Result<(), String> {
    let index = wrap_instance_children(&instance.name, children, defs, cx, nest, grid)?;
    let t = parent.then(&Transform::from_attrs(&instance.attrs));
    let invisible = instance.attr("visible") == Some("false");
    let cxform = leaf_color_transform(instance, 1.0, invisible);
    let filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(instance, &mut cx.gates)
    };
    let blend = placement_blend(instance, false, cx);
    stage.push_cx(FxgTarget::Group(index), &t, 1.0, cxform, blend, filters);
    Ok(())
}

/// Definition instance with a `<mask>` child (Java
/// `graphicContentNode` mask branch `:363-402` +
/// `placeObjectInstance` `:739-759`): mask content first
/// (leaf else-branch clip = mask depth + 1), then the instance
/// sprite wrapping the definition content — into a
/// `MaskFilter` wrap when the instance carries filters.
#[expect(
    clippy::too_many_arguments,
    reason = "masked-instance emit inputs mirror emit_leaf's context"
)]
pub(super) fn emit_masked_instance(
    node: &FxgNode,
    children: &[FxgNode],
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
    let cxform = leaf_color_transform(node, parent_alpha, invisible);
    let filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(node, &mut cx.gates)
    };
    let blend = placement_blend(node, false, cx);
    let Some(mask) = mask_child(node) else {
        return Ok(());
    };
    let mask_ok = mask_usable(node, mask, defs, &mut cx.gates);
    let mut wrap = Stage::default();
    let deferred = mask_ok && filters.is_some();
    let target: &mut Stage = if deferred { &mut wrap } else { &mut *stage };
    if mask_ok && let Some(content) = effective_mask(mask, defs) {
        emit_mask_into(content, &t, defs, cx, target, nest + 1, grid, 1)?;
    }
    let inner_filters = if mask_ok { None } else { filters.clone() };
    let index = wrap_instance_children(&node.name, children, defs, cx, nest, grid)?;
    target.push_cx(
        FxgTarget::Group(index),
        &t,
        parent_alpha,
        cxform,
        blend,
        inner_filters,
    );
    if deferred {
        wrap_stage_filters(wrap, filters, cx, stage);
    }
    Ok(())
}

/// Definition-instance dispatch (`emit_node` "other" arm):
/// masked instances sprite-wrap via `emit_masked_instance`;
/// plain instances inline their content (instance filters /
/// blendMode gate — no placement exists when inlined).
#[expect(
    clippy::too_many_arguments,
    reason = "instance emit inputs mirror emit_node's context chain"
)]
pub(super) fn emit_definition_instance(
    node: &FxgNode,
    children: &[FxgNode],
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<FxgScalingGrid>,
) -> Result<(), String> {
    if mask_child(node).is_some() {
        return emit_masked_instance(
            node,
            children,
            parent,
            parent_alpha,
            defs,
            cx,
            stage,
            nest,
            grid,
        );
    }
    if has_filters(node) {
        cx.gates.push(FxgGate {
            element: "filters",
            reason: "filters on a definition instance are not emitted",
        });
    }
    if node.attr("blendMode").is_some() {
        cx.gates.push(FxgGate {
            element: "blendMode",
            reason: "blendMode on a definition instance is not emitted",
        });
    }
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    // Inline definition content is `GroupDefinitionNode`
    // content: no scale-grid context reaches children.
    for child in children {
        emit_node(child, &t, alpha, defs, cx, stage, nest + 1, grid, true)?;
    }
    Ok(())
}
