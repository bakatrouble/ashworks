#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

//! Leaf shape construction (flat and bitmap-clip paths), split from
//! `node.rs` for file size: Java `FXG2SWFTranscoder.createDefineShape`
//! plus the `placeDefineShape` bitmap-clip split.

use super::super::bounds::{edge_bounds, shape_bounds};
use super::super::gradient::bitmap_clip_matrix;
use super::super::lower::{LowerMode, lower_records};
use super::super::paint::{SwfPaint, paint_for};
use super::super::path::{Seg, geometry_for};
use super::super::tree::FxgNode;
use super::state::{BitmapSlot, FxgCx, Stage};
use super::transform::Transform;
use super::{FxgGroup, FxgPiece, FxgPlacement, FxgTarget};

/// Register a built shape: piece order plus the next shape id.
pub(super) fn push_shape(cx: &mut FxgCx, shape: swf::Shape) -> usize {
    let index = cx.shapes.len();
    cx.shapes.push(shape);
    cx.order.push(FxgPiece::Shape(index));
    cx.shape_id += 1;
    index
}

/// One display-list placement for the clip structure's sprites.
#[allow(
    clippy::too_many_arguments,
    reason = "placement fields mirror FxgPlacement's construction sites"
)]
pub(super) fn placed(
    depth: u16,
    target: FxgTarget,
    matrix: swf::Matrix,
    alpha: Option<f32>,
    color_transform: Option<swf::ColorTransform>,
    blend_mode: Option<swf::BlendMode>,
    clip_depth: Option<u16>,
    filters: Option<Vec<swf::Filter>>,
) -> FxgPlacement {
    FxgPlacement {
        depth,
        matrix,
        alpha,
        color_transform,
        blend_mode,
        filters,
        clip_depth,
        target,
    }
}

/// Place a clipped bitmap's image sprite, wrapping it in a
/// `MaskFilter` sprite when the leaf carries filters (Java
/// defers filters past clipping so Flash processes masks first:
/// `bitmapWithClip` `:233-243`, `placeDefineShape` `:997-1008`).
/// The wrapper placement rides a fresh identity context with the
/// filter list.
pub(super) fn place_image_sprite(
    image_group_index: usize,
    filters: Option<Vec<swf::Filter>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
) {
    let target = match filters {
        Some(list) if !list.is_empty() => {
            let filter_index = cx.groups.len();
            cx.groups.push(FxgGroup {
                placements: vec![placed(
                    1,
                    FxgTarget::Group(image_group_index),
                    swf::Matrix::default(),
                    None,
                    None,
                    None,
                    None,
                    Some(list),
                )],
                scaling_grid: None,
            });
            cx.order.push(FxgPiece::Group(filter_index));
            FxgTarget::Group(filter_index)
        }
        _ => FxgTarget::Group(image_group_index),
    };
    stage.push_placed(target, swf::Matrix::default(), None, None);
}

/// Java `placeDefineShape` bitmap-clip path
/// (`FXG2SWFTranscoder.java:880-1011`): the leaf splits into a
/// `BitmapFill_Clip` sprite (image-sized solid rect placed by the
/// clip matrix), the bitmap-filled shape (`DefineBitsLossless2`
/// defined between the two sprites), and — with a stroke — a
/// separate stroke-only shape; the image sprite masks the fill with
/// the clip sprite at depth 1 (clip depth 2) and rides the parent
/// stage under a fresh identity context. Leaf filters defer past
/// clipping to a `MaskFilter` sprite (`:997-1008`).
#[allow(
    clippy::too_many_arguments,
    reason = "clip-leaf construction inputs mirror emit_leaf's context"
)]
pub(super) fn emit_bitmap_clip_leaf(
    node: &FxgNode,
    fill_node: &FxgNode,
    slot: &BitmapSlot,
    t: &Transform,
    parent_alpha: f32,
    color_transform: Option<swf::ColorTransform>,
    filters: Option<Vec<swf::Filter>>,
    segs: &[Seg],
    mode: LowerMode,
    cx: &mut FxgCx,
    stage: &mut Stage,
) -> Result<(), String> {
    let prelim = lower_records(segs, &Transform::default(), mode, false, false);
    let edge = edge_bounds(node, &prelim);
    let shape_b = shape_bounds(node, &prelim, edge);
    let paint = paint_for(
        node,
        Some((slot.index, slot.width, slot.height)),
        &edge,
        &shape_b,
        cx.file_version_v1,
    )?;
    let leaf_matrix = t.matrix();
    let leaf_alpha = if color_transform.is_some() {
        None
    } else {
        (parent_alpha < 1.0).then_some(parent_alpha)
    };
    // Inner image/stroke placements ride the leaf context (blend
    // included, `:953,994`); the clip sprite above stays blendless.
    let blend = super::state::placement_blend(node, false, cx);

    let clip_shape_index = push_clip_shape(slot, cx)?;

    // `BitmapFill_Clip` sprite (`:921-937`): the clip shape placed by
    // the clip matrix alone (no leaf transform, no blend).
    let clip_matrix = bitmap_clip_matrix(
        fill_node,
        slot.width,
        slot.height,
        &edge,
        cx.file_version_v1,
    );
    let clip_group_index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: vec![placed(
            1,
            FxgTarget::Shape(clip_shape_index),
            clip_matrix,
            None,
            None,
            None,
            None,
            None,
        )],
        scaling_grid: None,
    });
    cx.order.push(FxgPiece::Group(clip_group_index));

    cx.note_bitmap(slot);

    // Image shape (`:940-963`): edge bounds, fill only.
    let image_index = push_shape(
        cx,
        build_shape_paint(
            node,
            node,
            segs,
            mode,
            SwfPaint {
                fill: paint.fill,
                line_styles: Vec::new(),
            },
            true,
            cx.shape_id,
        ),
    );

    // Stroke shape (`:965-994`): stroke-expanded bounds, no fill.
    // Leaf filters are deferred past clipping (see
    // `place_image_sprite`); the inner placements carry none.
    let leaves = |depth, target| {
        placed(
            depth,
            target,
            leaf_matrix,
            leaf_alpha,
            color_transform,
            blend,
            None,
            None,
        )
    };
    let mut placements = vec![
        placed(
            1,
            FxgTarget::Group(clip_group_index),
            leaf_matrix,
            None,
            None,
            None,
            Some(2),
            None,
        ),
        leaves(2, FxgTarget::Shape(image_index)),
    ];
    if !paint.line_styles.is_empty() {
        let stroke_index = push_stroke_shape(node, segs, mode, paint.line_styles, cx);
        placements.push(leaves(3, FxgTarget::Shape(stroke_index)));
    }

    // `BitmapFill` image sprite (`:917,995-997`), placed by the caller
    // stage under a fresh context (identity, no blend).
    let image_group_index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements,
        scaling_grid: None,
    });
    cx.order.push(FxgPiece::Group(image_group_index));
    place_image_sprite(image_group_index, filters, cx, stage);
    Ok(())
}

/// The stroke shape (`FXG2SWFTranscoder.java:965-994`): the leaf
/// records with line styles only and stroke-expanded bounds.
fn push_stroke_shape(
    node: &FxgNode,
    segs: &[Seg],
    mode: LowerMode,
    line_styles: Vec<swf::LineStyle>,
    cx: &mut FxgCx,
) -> usize {
    push_shape(
        cx,
        build_shape_paint(
            node,
            node,
            segs,
            mode,
            SwfPaint {
                fill: None,
                line_styles,
            },
            false,
            cx.shape_id,
        ),
    )
}

/// The clip shape: `ShapeHelper.rectangle(0, 0, imageTag.width,
/// imageTag.height)` solid-filled (`FXG2SWFTranscoder.java:923-924`;
/// the default `SolidColorFillNode` is opaque black).
fn push_clip_shape(slot: &BitmapSlot, cx: &mut FxgCx) -> Result<usize, String> {
    push_solid_rect(f64::from(slot.width), f64::from(slot.height), cx)
}

/// Solid black rect shape of the given pixel size (`ShapeHelper`
/// rectangle + default `SolidColorFillNode`).
pub(super) fn push_solid_rect(
    width_px: f64,
    height_px: f64,
    cx: &mut FxgCx,
) -> Result<usize, String> {
    let clip_node = FxgNode {
        name: "Rect".to_string(),
        attrs: vec![
            ("width".to_string(), width_px.to_string()),
            ("height".to_string(), height_px.to_string()),
        ],
        children: Vec::new(),
    };
    let clip_segs = geometry_for(&clip_node)?;
    let shape = build_shape_paint(
        &clip_node,
        &clip_node,
        &clip_segs,
        LowerMode::Helper,
        SwfPaint {
            fill: Some(swf::FillStyle::Color(swf::Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            })),
            line_styles: Vec::new(),
        },
        false,
        cx.shape_id,
    );
    Ok(push_shape(cx, shape))
}

/// Build the leaf `DefineShape`: Java computes bounds from the record
/// stream before building paints (gradient matrices consume them), so
/// lower once style-free for the bounds, then again with real styles.
/// Shape records stay in the element's own space; position, scale and
/// rotation live in the placement matrix.
#[allow(
    clippy::too_many_arguments,
    reason = "leaf construction inputs (geometry, paint source, ids) mirror emit_leaf's context"
)]
pub(super) fn build_shape(
    geometry_node: &FxgNode,
    node: &FxgNode,
    segs: &[super::super::path::Seg],
    mode: LowerMode,
    image_paint: Option<SwfPaint>,
    bitmap: Option<(u16, u32, u32)>,
    v1: bool,
    shape_id: u16,
) -> Result<swf::Shape, String> {
    let prelim = lower_records(segs, &Transform::default(), mode, false, false);
    let edge = edge_bounds(geometry_node, &prelim);
    let shape_b = shape_bounds(geometry_node, &prelim, edge);
    let paint = match image_paint {
        Some(p) => p,
        None => paint_for(node, bitmap, &edge, &shape_b, v1)?,
    };
    Ok(build_shape_paint(
        geometry_node,
        node,
        segs,
        mode,
        paint,
        false,
        shape_id,
    ))
}

/// Build a leaf shape from an explicit paint (the bitmap-clip path
/// splits fill and stroke into separate shapes). `use_edge_bounds`
/// pins the shape bounds to the edge bounds (Java's fill shape,
/// `FXG2SWFTranscoder.java:956`); otherwise the stroke-expanded
/// shape bounds ride, as for flat leaves.
#[allow(
    clippy::too_many_arguments,
    reason = "leaf construction inputs mirror build_shape's context"
)]
pub(super) fn build_shape_paint(
    geometry_node: &FxgNode,
    node: &FxgNode,
    segs: &[Seg],
    mode: LowerMode,
    paint: SwfPaint,
    use_edge_bounds: bool,
    shape_id: u16,
) -> swf::Shape {
    let prelim = lower_records(segs, &Transform::default(), mode, false, false);
    let edge = edge_bounds(geometry_node, &prelim);
    let shape_b = shape_bounds(geometry_node, &prelim, edge);
    let records = lower_records(
        segs,
        &Transform::default(),
        mode,
        paint.fill.is_some(),
        !paint.line_styles.is_empty(),
    );
    let flags = if geometry_node.name == "Path"
        && paint.fill.is_some()
        && node.attr("winding") == Some("nonZero")
    {
        swf::ShapeFlag::NON_ZERO_WINDING_RULE
    } else {
        swf::ShapeFlag::empty()
    };
    let rect = |b: (i32, i32, i32, i32)| swf::Rectangle {
        x_min: swf::Twips::new(b.0),
        x_max: swf::Twips::new(b.1),
        y_min: swf::Twips::new(b.2),
        y_max: swf::Twips::new(b.3),
    };
    swf::Shape {
        version: 4,
        id: shape_id,
        shape_bounds: rect(if use_edge_bounds { edge } else { shape_b }),
        edge_bounds: rect(edge),
        flags,
        styles: swf::ShapeStyles {
            fill_styles: paint.fill.into_iter().collect(),
            line_styles: paint.line_styles,
        },
        shape: records,
    }
}
