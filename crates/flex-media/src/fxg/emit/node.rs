#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::classify::{FxgGate, parse_f32};
use super::super::filters::{has_filters, leaf_filters};
use super::super::lower::LowerMode;
use super::super::paint::{SwfPaint, bitmap_fill_needs_clip, bitmap_image_fill};
use super::super::path::geometry_for;
use super::super::tree::FxgNode;
use super::image::{ImageLeaf, emit_image_special};
use super::leaf::{build_shape, emit_bitmap_clip_leaf, push_shape};
use super::mask::emit_leaf;
use super::state::{BitmapSlot, FxgCx, Stage, placement_blend};
use super::transform::{Transform, explicit_color_transform, leaf_color_transform};
use super::{FxgGroup, FxgPiece, FxgTarget};
use std::collections::HashMap;

/// Resolve a shape leaf's `BitmapFill` slot/paint tuple and clip
/// fill node; `None` gates the leaf (sibling art survives).
type BitmapFillInputs<'a> = (
    Option<(u16, u32, u32)>,
    Option<BitmapSlot>,
    Option<&'a FxgNode>,
);

fn bitmap_fill_inputs<'a>(
    node: &'a FxgNode,
    cx: &mut FxgCx,
    in_mask: bool,
) -> Option<BitmapFillInputs<'a>> {
    let Ok(slot) = cx.bitmap_slot(node) else {
        cx.gates.push(FxgGate {
            element: "BitmapFill",
            reason: "BitmapFill image is missing or undecodable; the bitmap-filled leaf is not emitted",
        });
        return None;
    };
    let fill_node = node
        .children
        .iter()
        .find(|c| c.name == "fill")
        .and_then(|f| f.children.iter().find(|c| c.name == "BitmapFill"));
    // Java `placeDefineShape` clip path (`FXG2SWFTranscoder.java:880`),
    // disabled for mask content (`!isPartofClipMask`).
    let clip_fill = fill_node
        .filter(|f| bitmap_fill_needs_clip(f, cx.file_version_v1))
        .filter(|_| !in_mask);
    let bitmap = slot.map(|s| (s.index, s.width, s.height));
    Some((bitmap, slot, clip_fill))
}

/// Leaf shape emission with precomputed transform/filters.
#[allow(
    clippy::too_many_arguments,
    reason = "leaf emit inputs mirror the graphic-context chain"
)]
pub(super) fn emit_leaf_inner(
    node: &FxgNode,
    t: &Transform,
    parent_alpha: f32,
    cx: &mut FxgCx,
    stage: &mut Stage,
    grid: Option<super::FxgScalingGrid>,
    invisible: bool,
    filters: Option<Vec<swf::Filter>>,
) -> Result<(), String> {
    // Image elements define their raster first; a missing or
    // undecodable image gates the leaf, sibling art survives.
    let is_image = node.name.starts_with("Bitmap") && node.name != "BitmapFill";
    let image_rect: FxgNode;
    let (geometry_node, image_paint, bitmap, slot, clip_fill) = if is_image {
        let color_transform = leaf_color_transform(node, parent_alpha, invisible);
        // Java `bitmap()` dispatch (`FXG2SWFTranscoder.java:251-310`).
        let slot = match emit_image_special(
            node,
            t,
            parent_alpha,
            color_transform,
            filters.clone(),
            cx,
            stage,
            grid,
            invisible,
            cx.in_mask,
        )? {
            ImageLeaf::Handled => return Ok(()),
            ImageLeaf::Plain(slot, rect) => {
                image_rect = rect;
                slot
            }
        };
        let paint = SwfPaint {
            fill: Some(bitmap_image_fill(
                node,
                slot.index,
                slot.width,
                slot.height,
                cx.file_version_v1,
            )),
            line_styles: Vec::new(),
        };
        (&image_rect, Some(paint), None, Some(slot), None)
    } else if invisible {
        (
            node,
            Some(SwfPaint {
                fill: None,
                line_styles: Vec::new(),
            }),
            None,
            None,
            None,
        )
    } else {
        match bitmap_fill_inputs(node, cx, cx.in_mask) {
            None => return Ok(()),
            Some((bitmap, slot, clip_fill)) => (node, None, bitmap, slot, clip_fill),
        }
    };
    let segs = geometry_for(geometry_node)?;
    let mode = match geometry_node.name.as_str() {
        "Ellipse" => LowerMode::Ellipse,
        "Path" => LowerMode::Path,
        _ => LowerMode::Helper,
    };
    let color_transform = leaf_color_transform(node, parent_alpha, invisible);
    if let (Some(fill_node), Some(slot)) = (clip_fill, &slot) {
        return emit_bitmap_clip_leaf(
            node,
            fill_node,
            slot,
            t,
            parent_alpha,
            color_transform,
            filters,
            &segs,
            mode,
            cx,
            stage,
        );
    }
    if let Some(slot) = &slot {
        cx.note_bitmap(slot);
    }
    let shape = build_shape(
        geometry_node,
        node,
        &segs,
        mode,
        image_paint,
        bitmap,
        cx.file_version_v1,
        cx.shape_id,
    )?;
    let index = push_shape(cx, shape);
    let blend = placement_blend(node, false, cx);
    stage.push_cx(
        FxgTarget::Shape(index),
        t,
        parent_alpha,
        color_transform,
        blend,
        filters,
    );
    Ok(())
}

/// One `Group`: its own frameless `DefineSprite`, children placed
/// relative to the group origin, group transform/alpha on its
/// parent placement.
#[allow(
    clippy::too_many_arguments,
    reason = "group emit inputs mirror emit_node's context chain"
)]
fn emit_group(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<super::FxgScalingGrid>,
    in_definition: bool,
) -> Result<(), String> {
    // Java DOM parse throws here (`GroupNode.java:160-163`); the
    // compile path rejects first in the SAX validator. The direct
    // emit API mirrors the abort instead of carrying both.
    if node.attr("rotation").is_some() && super::scaling_grid_of(node).is_some() {
        return Err(
            "A Group that defines scale grid cannot specify rotation attribute.".to_string(),
        );
    }
    if super::mask::mask_child(node).is_some() {
        return super::mask::emit_masked_group(
            node,
            parent,
            parent_alpha,
            defs,
            cx,
            stage,
            nest,
            grid,
            in_definition,
        );
    }
    // Reference layout: a group is its own frameless DefineSprite.
    // Children place relative to the group origin; the group's
    // transform and alpha ride on its placement in the parent.
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    // Scale-grid context for children (`GroupNode.java:85`);
    // definition content contributes none.
    let own_grid = super::scaling_grid_of(node);
    let child_grid = if in_definition {
        None
    } else {
        own_grid.or(grid)
    };
    // Group filters ride the group placement (`:454`); the
    // `<filters>` child is consumed here, not re-emitted.
    let filters = if cx.suppress_filters {
        None
    } else {
        leaf_filters(node, &mut cx.gates)
    };
    let identity = Transform::default();
    let mut inner = Stage::default();
    for child in &node.children {
        if child.name == "filters" {
            continue;
        }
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
    if !inner.placements.is_empty() {
        let index = cx.groups.len();
        cx.groups.push(FxgGroup {
            placements: inner.placements,
            scaling_grid: own_grid,
        });
        cx.order.push(FxgPiece::Group(index));
        // Java `graphicContentNode`: invisible groups ride an
        // alpha-0 color transform on their placement.
        let blend = placement_blend(node, true, cx);
        if node.attr("visible") == Some("false") {
            stage.push_cx(
                FxgTarget::Group(index),
                &t,
                alpha,
                Some(swf::ColorTransform {
                    a_multiply: swf::Fixed8::from_f32(0.0),
                    ..swf::ColorTransform::IDENTITY
                }),
                blend,
                filters,
            );
        } else {
            stage.push(FxgTarget::Group(index), &t, alpha, filters, blend);
        }
    }
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "emit recursion inputs (transform, alpha, grid context, definitions) mirror the graphic-context chain"
)]
pub(super) fn emit_node(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
    grid: Option<super::FxgScalingGrid>,
    in_definition: bool,
) -> Result<(), String> {
    if nest > 32 {
        return Err("FXG nesting too deep".to_string());
    }
    match node.name.as_str() {
        "Group" => {
            emit_group(
                node,
                parent,
                parent_alpha,
                defs,
                cx,
                stage,
                nest,
                grid,
                in_definition,
            )?;
        }
        "Path" | "Rect" | "Ellipse" | "Line" | "BitmapImage" | "BitmapGraphic" => {
            emit_leaf(node, parent, parent_alpha, defs, cx, stage, nest, grid)?;
        }
        // Lowered separately into FxgSwf.definitions; skip inline.
        "Definition"
        | "Library"
        | "Private"
        | "metadata"
        | "fill"
        | "stroke"
        | "SolidColor"
        | "LinearGradient"
        | "RadialGradient"
        | "SolidColorStroke"
        | "LinearGradientStroke"
        | "RadialGradientStroke"
        | "GradientEntry"
        | "BitmapFill" => {}
        "RichText" | "TextGraphic" => {
            // Text lowers through a generated AS3 wrapper; the SWF
            // keeps an empty sprite placed by the Flex text context
            // (parent transform only, no blend, explicit CXForm).
            // Filters ride the placement (unless hoisted by a
            // masked ancestor group).
            let filters = if cx.suppress_filters {
                None
            } else {
                leaf_filters(node, &mut cx.gates)
            };
            let index = cx.groups.len();
            cx.groups.push(FxgGroup::default());
            cx.order.push(FxgPiece::Group(index));
            stage.push_text(
                FxgTarget::Group(index),
                parent,
                explicit_color_transform(node),
                filters,
            );
        }
        "filters" => {
            cx.gates.push(FxgGate {
                element: "filters",
                reason: "stray FXG filters element outside a leaf or group; not emitted",
            });
        }
        other => {
            if let Some(children) = defs.get(other) {
                // Instance filters have no placement when inlined.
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
            } else {
                // Unknown element: walk children so sibling art survives.
                for child in &node.children {
                    emit_node(
                        child,
                        parent,
                        parent_alpha,
                        defs,
                        cx,
                        stage,
                        nest + 1,
                        grid,
                        false,
                    )?;
                }
            }
        }
    }
    Ok(())
}
