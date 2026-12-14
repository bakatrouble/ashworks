#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::blend::{blend_mode, needs_pixel_bender};
use super::super::bounds::{edge_bounds, shape_bounds};
use super::super::classify::{FxgGate, parse_f32};
use super::super::lower::{LowerMode, lower_records};
use super::super::paint::{SwfPaint, bitmap_image_fill, paint_for};
use super::super::path::geometry_for;
use super::super::tree::FxgNode;
use super::state::{FxgCx, Stage, embed_key};
use super::transform::Transform;
use super::{FxgGroup, FxgPiece, FxgTarget};
use std::collections::HashMap;

/// Placement color transform for a leaf, mirroring Java
/// `GraphicContentNode.createGraphicContext` + `TypeHelper.cxFormWithAlpha`:
/// an explicit `<colorTransform><ColorTransform …/></colorTransform>`
/// child wins (multipliers default 1.0, offsets default 0, parsed
/// offsets clamp to ±255); otherwise the leaf's own `alpha` attribute
/// becomes an alpha-multiplier transform, scaled by the inherited
/// `parent_alpha` (definition-instance flow). No transform when neither
/// is present (the caller's alpha path applies).
fn leaf_color_transform(
    node: &FxgNode,
    parent_alpha: f32,
    invisible: bool,
) -> Option<swf::ColorTransform> {
    // Java `graphicContentNode`: `visible="false"` overwrites the
    // node's color transform with alpha multiplier/offset 0.
    if invisible {
        return Some(swf::ColorTransform {
            a_multiply: swf::Fixed8::from_f32(0.0),
            ..swf::ColorTransform::IDENTITY
        });
    }
    let ct = node
        .children
        .iter()
        .find(|c| c.name == "colorTransform")
        .and_then(|c| c.children.iter().find(|k| k.name == "ColorTransform"));
    if let Some(ct) = ct {
        let mult = |name: &str| swf::Fixed8::from_f32(parse_f32(ct.attr(name), 1.0));
        let off = |name: &str| parse_f32(ct.attr(name), 0.0).clamp(-255.0, 255.0) as i16;
        return Some(swf::ColorTransform {
            r_multiply: mult("redMultiplier"),
            g_multiply: mult("greenMultiplier"),
            b_multiply: mult("blueMultiplier"),
            a_multiply: mult("alphaMultiplier"),
            r_add: off("redOffset"),
            g_add: off("greenOffset"),
            b_add: off("blueOffset"),
            a_add: off("alphaOffset"),
        });
    }
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    (alpha < 1.0).then_some(swf::ColorTransform {
        a_multiply: swf::Fixed8::from_f32(alpha),
        ..swf::ColorTransform::IDENTITY
    })
}

/// Lower one leaf element (`Path`/`Rect`/`Ellipse`/`Line`, or an image
/// element) to a shape placed on `stage`. Image elements are a rect of their
/// size filled with the image.
fn emit_leaf(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
) -> Result<(), String> {
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    // An image element is a rectangle of its size filled with the
    // image (`BitmapImage` source, `@Embed`); a `BitmapFill` leaf
    // defines its image from the fill. Either image defines first
    // (`DefineBitsLossless2`). A missing or undecodable image gates
    // the leaf and keeps the sibling art.
    let is_image = node.name.starts_with("Bitmap") && node.name != "BitmapFill";
    // Java `graphicContentNode`: invisible shape leaves keep their
    // records but lose fill and stroke (and get the alpha-0 CXForm).
    let invisible = node.attr("visible") == Some("false");
    let image_rect = FxgNode {
        name: "Rect".to_string(),
        attrs: node.attrs.clone(),
        children: Vec::new(),
    };
    let (geometry_node, image_paint, bitmap) = if is_image {
        let slot = node
            .attr("source")
            .and_then(embed_key)
            .and_then(|key| cx.define_bitmap(&key).ok());
        let Some(slot) = slot else {
            cx.gates.push(FxgGate {
                element: "BitmapImage",
                reason: "BitmapImage source is missing, not an @Embed, or undecodable; the image is not emitted",
            });
            return Ok(());
        };
        let (img_w, img_h) = cx
            .bitmaps
            .get(usize::from(slot))
            .map_or((0, 0), |b| (u32::from(b.width), u32::from(b.height)));
        let paint = SwfPaint {
            fill: Some(bitmap_image_fill(
                node,
                slot,
                img_w,
                img_h,
                cx.file_version_v1,
            )),
            line_styles: Vec::new(),
        };
        (&image_rect, Some(paint), None)
    } else if invisible {
        (
            node,
            Some(SwfPaint {
                fill: None,
                line_styles: Vec::new(),
            }),
            None,
        )
    } else {
        let Ok(slot) = cx.bitmap_slot(node) else {
            cx.gates.push(FxgGate {
            element: "BitmapFill",
            reason: "BitmapFill image is missing or undecodable; the bitmap-filled leaf is not emitted",
        });
            return Ok(());
        };
        let bitmap = slot.map(|s| {
            let (w, h) = cx
                .bitmaps
                .get(usize::from(s))
                .map_or((0, 0), |b| (u32::from(b.width), u32::from(b.height)));
            (s, w, h)
        });
        (node, None, bitmap)
    };
    // Java `graphicContentNode` processes a leaf mask before emitting the
    // leaf itself (`FXG2SWFTranscoder.java:366-389`); the mask art lands in
    // the parent stage and its last placement clips the leaf's depths.
    if let Some(mask) = node.children.iter().find(|c| c.name == "mask") {
        let before = stage.placements.len();
        for m in &mask.children {
            emit_node(m, parent, parent_alpha, defs, cx, stage, nest + 1)?;
        }
        // The mask's art is usually wrapped in a Group (Java
        // `FXG2SWFTranscoder.mask`:537-576 lowers it as a group sprite);
        // in the flat emit that group's placements are the last one or
        // more entries in this stage.
        let placed = stage.placements.len() - before;
        if placed > 0
            && let Some(last) = stage.placements.get_mut(before + placed - 1)
        {
            last.clip_depth = Some(last.depth + 1);
            if node.attr("maskType") == Some("alpha") {
                last.is_bitmap_cached = Some(true);
            }
        }
    }
    let segs = geometry_for(geometry_node)?;
    let mode = match geometry_node.name.as_str() {
        "Ellipse" => LowerMode::Ellipse,
        "Path" => LowerMode::Path,
        _ => LowerMode::Helper,
    };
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
    let index = cx.shapes.len();
    cx.shapes.push(shape);
    cx.order.push(FxgPiece::Shape(index));
    cx.shape_id += 1;
    let color_transform = leaf_color_transform(node, parent_alpha, invisible);
    // Java `graphicContentNode` maps AUTO→NORMAL for non-group nodes
    // (`FXG2SWFTranscoder.java:358-359`) and `placeObject` writes the
    // ordinal into the PO3 blend byte (`:641-655`).
    stage.push_full(
        FxgTarget::Shape(index),
        &t,
        parent_alpha,
        color_transform,
        blend_mode(node, false),
        None,
        None,
    );
    Ok(())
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
fn build_shape(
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
    Ok(swf::Shape {
        version: 4,
        id: shape_id,
        shape_bounds: rect(shape_b),
        edge_bounds: rect(edge),
        flags,
        styles: swf::ShapeStyles {
            fill_styles: paint.fill.into_iter().collect(),
            line_styles: paint.line_styles,
        },
        shape: records,
    })
}

pub(super) fn emit_node(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    defs: &HashMap<String, Vec<FxgNode>>,
    cx: &mut FxgCx,
    stage: &mut Stage,
    nest: u8,
) -> Result<(), String> {
    if nest > 32 {
        return Err("FXG nesting too deep".to_string());
    }
    match node.name.as_str() {
        "Group" => {
            // Reference layout: a group is its own frameless DefineSprite.
            // Children place relative to the group origin; the group's
            // transform and alpha ride on its placement in the parent.
            let local = Transform::from_attrs(&node.attrs);
            let t = parent.then(&local);
            let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
            let identity = Transform::default();
            let mut inner = Stage::default();
            // Java `group` processes the mask first (FXG2SWFTranscoder.java
            // :457-504) so depth order is mask, then children; the mask's
            // clip depth covers every child that follows (`:586-592`).
            // The `<mask>` element itself is not a display-list node —
            // its contained art is.
            let mut mask_placements = 0usize;
            for child in &node.children {
                if child.name == "mask" {
                    for m in &child.children {
                        emit_node(m, &identity, 1.0, defs, cx, &mut inner, nest + 1)?;
                        mask_placements += 1;
                    }
                    continue;
                }
                emit_node(child, &identity, 1.0, defs, cx, &mut inner, nest + 1)?;
            }
            let total_placements = inner.placements.len() as u16;
            if mask_placements > 0
                && let Some(last) = inner.placements.get_mut(mask_placements - 1)
            {
                last.clip_depth = Some(last.depth + total_placements);
                if node.attr("maskType") == Some("alpha") {
                    last.is_bitmap_cached = Some(true);
                }
            }
            if !inner.placements.is_empty() {
                let index = cx.groups.len();
                cx.groups.push(FxgGroup {
                    placements: inner.placements,
                });
                cx.order.push(FxgPiece::Group(index));
                // Java `graphicContentNode`: invisible groups ride an
                // alpha-0 color transform on their placement.
                let cxform =
                    (node.attr("visible") == Some("false")).then_some(swf::ColorTransform {
                        a_multiply: swf::Fixed8::from_f32(0.0),
                        ..swf::ColorTransform::IDENTITY
                    });
                // Java `FlexFXG2SWFTranscoder.group` (= base group then
                // advancedGraphics): PixelBender blends set cacheAsBitmap
                // on the wrapper sprite's placement (`:331-338`, `:424-429`).
                let cached = needs_pixel_bender(node).then_some(true);
                stage.push_full(
                    FxgTarget::Group(index),
                    &t,
                    alpha,
                    cxform,
                    blend_mode(node, true),
                    None,
                    cached,
                );
            }
        }
        "Path" | "Rect" | "Ellipse" | "Line" | "BitmapImage" | "BitmapGraphic" => {
            emit_leaf(node, parent, parent_alpha, defs, cx, stage, nest)?;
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
            // Reference: text content lowers through a generated AS3 wrapper
            // (FlexFXG2SWFTranscoder), so the SWF keeps only an empty
            // frameless sprite for the element, placed like any other piece.
            let local = Transform::from_attrs(&node.attrs);
            let t = parent.then(&local);
            let index = cx.groups.len();
            cx.groups.push(FxgGroup::default());
            cx.order.push(FxgPiece::Group(index));
            stage.push_full(
                FxgTarget::Group(index),
                &t,
                parent_alpha,
                None,
                blend_mode(node, false),
                None,
                None,
            );
        }
        "filters" => {
            cx.gates.push(FxgGate {
                element: "filters",
                reason: "FXG filters shell to AS3 in FlexFXG2SWFTranscoder (PixelBender blends), no DefineShape equivalent",
            });
        }
        other => {
            if let Some(children) = defs.get(other) {
                let local = Transform::from_attrs(&node.attrs);
                let t = parent.then(&local);
                let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
                for child in children {
                    emit_node(child, &t, alpha, defs, cx, stage, nest + 1)?;
                }
            } else {
                // Unknown element: walk children so sibling art survives.
                for child in &node.children {
                    emit_node(child, parent, parent_alpha, defs, cx, stage, nest + 1)?;
                }
            }
        }
    }
    Ok(())
}
