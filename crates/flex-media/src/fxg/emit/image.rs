#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

//! `BitmapImage`/`BitmapGraphic` element shapes (Java
//! `FXG2SWFTranscoder.bitmap`/`bitmapWithClip` and
//! `ImageHelper.createShapeForImage`/`create9SlicedShape`), split
//! from `leaf.rs` for file size.

use super::super::lower::LowerMode;
use super::super::paint::{SwfPaint, bitmap_image_fill, bitmap_image_needs_clipping};
use super::super::path::geometry_for;
use super::super::tree::FxgNode;
use super::FxgScalingGrid;
use super::leaf::{build_shape_paint, placed, push_shape, push_solid_rect};
use super::state::{BitmapSlot, FxgCx, Stage};
use super::transform::Transform;
use super::{FxgGroup, FxgPiece, FxgTarget};

/// Outcome of the image-element dispatch (`FXG2SWFTranscoder.bitmap`,
/// `:251-310`): the special paths (invisible solid rect, 9-sliced
/// shape, clip sprite) emit here; `Plain` carries the display-size
/// rect geometry for the caller's flat shape.
pub(super) enum ImageLeaf {
    Handled,
    Plain(FxgNode),
}

/// Java `bitmap()` dispatch for a resolved image element
/// (`FXG2SWFTranscoder.java:266-310`): the 9-slice context wins
/// over clipping; clipping needs an oversized clip-mode rect;
/// invisible elements degrade to a solid rect and never define
/// the image.
#[allow(
    clippy::too_many_arguments,
    reason = "image-leaf construction inputs mirror emit_leaf's context"
)]
pub(super) fn emit_image_special(
    node: &FxgNode,
    slot: &BitmapSlot,
    t: &Transform,
    parent_alpha: f32,
    color_transform: Option<swf::ColorTransform>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    grid: Option<FxgScalingGrid>,
    invisible: bool,
) -> Result<ImageLeaf, String> {
    if invisible {
        let clipped =
            bitmap_image_needs_clipping(node, slot.width, slot.height, cx.file_version_v1);
        let w = image_invisible_dim(slot.width, node, "width", clipped);
        let h = image_invisible_dim(slot.height, node, "height", clipped);
        cx.undefine_bitmap(slot);
        let index = push_solid_rect(w, h, cx)?;
        stage.push_cx(FxgTarget::Shape(index), t, parent_alpha, color_transform);
        return Ok(ImageLeaf::Handled);
    }
    if let Some(grid) = grid {
        cx.note_bitmap(slot);
        let index = push_nine_slice_shape(slot, grid, cx);
        stage.push_cx(FxgTarget::Shape(index), t, parent_alpha, color_transform);
        return Ok(ImageLeaf::Handled);
    }
    if bitmap_image_needs_clipping(node, slot.width, slot.height, cx.file_version_v1) {
        emit_bitmap_graphic_clip_leaf(node, slot, t, parent_alpha, color_transform, cx, stage)?;
        return Ok(ImageLeaf::Handled);
    }
    // Plain image: rect of the display size (node size, else the
    // image size — `createShapeForImage`, `ImageHelper.java:89-93`).
    let mut attrs: Vec<(String, String)> = node
        .attrs
        .iter()
        .filter(|(k, _)| k != "width" && k != "height")
        .cloned()
        .collect();
    attrs.push((
        "width".to_string(),
        image_display_dim(slot.width, node, "width").to_string(),
    ));
    attrs.push((
        "height".to_string(),
        image_display_dim(slot.height, node, "height").to_string(),
    ));
    Ok(ImageLeaf::Plain(FxgNode {
        name: "Rect".to_string(),
        attrs,
        children: Vec::new(),
    }))
}

/// Java clip-rect dimension for a bitmap element
/// (`FXG2SWFTranscoder.bitmapWithClip`, `:215-216`):
/// `(image < node) ? image : node`, with an unset node dimension
/// (NaN in Java) collapsing to 0.
pub(super) fn image_clip_dim(img_px: u32, node: &FxgNode, attr: &str) -> f64 {
    match node.attr(attr).and_then(|v| v.parse::<f64>().ok()) {
        Some(n) if f64::from(img_px) < n => f64::from(img_px),
        Some(n) => n,
        None => 0.0,
    }
}

/// Java invisible-bitmap-rect dimension (the `!visible` arm,
/// `FXG2SWFTranscoder.java:303-304` when clipping,
/// `:294-295` otherwise): unset node size falls back to the image.
pub(super) fn image_invisible_dim(img_px: u32, node: &FxgNode, attr: &str, clipped: bool) -> f64 {
    match node.attr(attr).and_then(|v| v.parse::<f64>().ok()) {
        Some(n) if clipped && f64::from(img_px) < n => f64::from(img_px),
        Some(n) => n,
        None => f64::from(img_px),
    }
}

/// The image element's display dimension: the node attribute, or
/// the image size when unset (`ImageHelper.createShapeForImage`,
/// `:89-93`).
pub(super) fn image_display_dim(img_px: u32, node: &FxgNode, attr: &str) -> f64 {
    node.attr(attr)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(f64::from(img_px))
}

/// Java `FXG2SWFTranscoder.bitmapWithClip`
/// (`FXG2SWFTranscoder.java:195-244`) for an oversized clip-mode
/// `BitmapImage`/`BitmapGraphic`: clip sprite (solid rect of
/// `min(image, node)` per axis, identity placement) masking the
/// image shape at depth 2, both placed by the leaf context; the
/// image sprite rides the parent stage under a fresh identity
/// context. Filter deferral to a `MaskFilter` sprite stays
/// unmodeled (the recorded filters residue).
#[allow(
    clippy::too_many_arguments,
    reason = "clip-leaf construction inputs mirror emit_leaf's context"
)]
pub(super) fn emit_bitmap_graphic_clip_leaf(
    node: &FxgNode,
    slot: &BitmapSlot,
    t: &Transform,
    parent_alpha: f32,
    color_transform: Option<swf::ColorTransform>,
    cx: &mut FxgCx,
    stage: &mut Stage,
) -> Result<(), String> {
    let clip_w = image_clip_dim(slot.width, node, "width");
    let clip_h = image_clip_dim(slot.height, node, "height");
    let clip_shape_index = push_solid_rect(clip_w, clip_h, cx)?;
    let clip_group_index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: vec![placed(
            1,
            FxgTarget::Shape(clip_shape_index),
            swf::Matrix::default(),
            None,
            None,
            None,
            None,
        )],
        scaling_grid: None,
    });
    cx.order.push(FxgPiece::Group(clip_group_index));

    cx.note_bitmap(slot);

    // Image shape (`createShapeForImage`, `ImageHelper.java:80-149`):
    // rect of the display size filled with the image.
    let rect_node = FxgNode {
        name: "Rect".to_string(),
        attrs: vec![
            (
                "width".to_string(),
                image_display_dim(slot.width, node, "width").to_string(),
            ),
            (
                "height".to_string(),
                image_display_dim(slot.height, node, "height").to_string(),
            ),
        ],
        children: Vec::new(),
    };
    let segs = geometry_for(&rect_node)?;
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
    let image_index = push_shape(
        cx,
        build_shape_paint(
            &rect_node,
            node,
            &segs,
            LowerMode::Helper,
            paint,
            false,
            cx.shape_id,
        ),
    );

    let leaf_alpha = if color_transform.is_some() {
        None
    } else {
        (parent_alpha < 1.0).then_some(parent_alpha)
    };
    let leaf_matrix = t.matrix();
    let image_group_index = cx.groups.len();
    cx.groups.push(FxgGroup {
        placements: vec![
            placed(
                1,
                FxgTarget::Group(clip_group_index),
                leaf_matrix,
                leaf_alpha,
                color_transform,
                Some(swf::BlendMode::Normal),
                Some(2),
            ),
            placed(
                2,
                FxgTarget::Shape(image_index),
                leaf_matrix,
                leaf_alpha,
                color_transform,
                Some(swf::BlendMode::Normal),
                None,
            ),
        ],
        scaling_grid: None,
    });
    cx.order.push(FxgPiece::Group(image_group_index));
    stage.push_placed(
        FxgTarget::Group(image_group_index),
        swf::Matrix::default(),
        None,
    );
    Ok(())
}

/// Java `ImageHelper.create9SlicedShape`
/// (`ImageHelper.java:335-434`): nine identical
/// `FILL_BITS_NOSMOOTH` fills (20x matrix) and the fixed
/// border/division record stream over the grid rect (twips).
/// Bounds are the image size (`bitmap()` passes NaN dimensions).
pub(super) fn push_nine_slice_shape(
    slot: &BitmapSlot,
    grid: super::FxgScalingGrid,
    cx: &mut FxgCx,
) -> usize {
    let tw = |v: f32| (f64::from(v) * 20.0) as i32;
    let cols = [
        tw(grid.0),
        tw(grid.2) - tw(grid.0),
        i32::try_from(slot.width).unwrap_or(i32::MAX) * 20 - tw(grid.2),
    ];
    let rows = [
        tw(grid.1),
        tw(grid.3) - tw(grid.1),
        i32::try_from(slot.height).unwrap_or(i32::MAX) * 20 - tw(grid.3),
    ];
    // Java `FILL_BITS | FILL_BITS_NOSMOOTH` = 0x42: unsmoothed and
    // repeating (`FillStyle.java:42-44`).
    let fill = || swf::FillStyle::Bitmap {
        id: slot.index,
        matrix: swf::Matrix {
            a: swf::Fixed16::from_f32(20.0),
            d: swf::Fixed16::from_f32(20.0),
            ..swf::Matrix::default()
        },
        is_smoothed: false,
        is_repeating: true,
    };
    let records = nine_slice_records(cols, rows);
    let bounds = swf::Rectangle {
        x_min: swf::Twips::new(0),
        x_max: swf::Twips::new(i32::try_from(slot.width).unwrap_or(i32::MAX) * 20),
        y_min: swf::Twips::new(0),
        y_max: swf::Twips::new(i32::try_from(slot.height).unwrap_or(i32::MAX) * 20),
    };
    push_shape(
        cx,
        swf::Shape {
            version: 4,
            id: cx.shape_id,
            shape_bounds: bounds,
            edge_bounds: bounds,
            flags: swf::ShapeFlag::empty(),
            styles: swf::ShapeStyles {
                fill_styles: (0..9).map(|_| fill()).collect(),
                line_styles: Vec::new(),
            },
            shape: records,
        },
    )
}

/// The fixed 44-record stream of `create9SlicedShape`
/// (`ImageHelper.java:376-427`); segment sizes are twips.
fn nine_slice_records(cols: [i32; 3], rows: [i32; 3]) -> Vec<swf::ShapeRecord> {
    // Java 5-arg `StyleChangeRecord(dx, dy, 0, fill0, fill1)`: move
    // set only when the delta is nonzero.
    let sc_move = |dx: i32, dy: i32, f0: u32, f1: u32| {
        swf::ShapeRecord::StyleChange(Box::new(swf::StyleChangeData {
            move_to: (dx != 0 || dy != 0)
                .then_some(swf::Point::new(swf::Twips::new(dx), swf::Twips::new(dy))),
            fill_style_0: (f0 > 0).then_some(f0),
            fill_style_1: (f1 > 0).then_some(f1),
            line_style: None,
            new_styles: None,
        }))
    };
    // Java 3-arg `StyleChangeRecord(0, fill0, fill1)`.
    let sc_styles = |f0: u32, f1: u32| {
        swf::ShapeRecord::StyleChange(Box::new(swf::StyleChangeData {
            move_to: None,
            fill_style_0: (f0 > 0).then_some(f0),
            fill_style_1: (f1 > 0).then_some(f1),
            line_style: None,
            new_styles: None,
        }))
    };
    let se = |dx: i32, dy: i32| swf::ShapeRecord::StraightEdge {
        delta: swf::PointDelta::new(swf::Twips::new(dx), swf::Twips::new(dy)),
    };
    vec![
        // border (:376-395)
        sc_move(0, rows[0], 0, 1),
        se(0, -rows[0]),
        se(cols[0], 0),
        sc_styles(0, 2),
        se(cols[1], 0),
        sc_styles(0, 3),
        se(cols[2], 0),
        se(0, rows[0]),
        sc_styles(0, 6),
        se(0, rows[1]),
        sc_styles(0, 9),
        se(0, rows[2]),
        se(-cols[2], 0),
        sc_styles(0, 8),
        se(-cols[1], 0),
        sc_styles(0, 7),
        se(-cols[0], 0),
        se(0, -rows[2]),
        sc_styles(0, 4),
        se(0, -rows[1]),
        // down 1 (:398-403)
        sc_move(cols[0], 0, 2, 1),
        se(0, rows[0]),
        sc_styles(5, 4),
        se(0, rows[1]),
        sc_styles(8, 7),
        se(0, rows[2]),
        // down 2 (:406-411)
        sc_move(cols[0] + cols[1], 0, 3, 2),
        se(0, rows[0]),
        sc_styles(6, 5),
        se(0, rows[1]),
        sc_styles(9, 8),
        se(0, rows[2]),
        // right 1 (:414-419)
        sc_move(0, rows[0], 1, 4),
        se(cols[0], 0),
        sc_styles(2, 5),
        se(cols[1], 0),
        sc_styles(3, 6),
        se(cols[2], 0),
        // right 2 (:422-427)
        sc_move(0, rows[0] + rows[1], 4, 7),
        se(cols[0], 0),
        sc_styles(5, 8),
        se(cols[1], 0),
        sc_styles(6, 9),
        se(cols[2], 0),
    ]
}
