#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::classify::{FxgGate, parse_f32};
use super::super::lower::LowerMode;
use super::super::paint::{SwfPaint, bitmap_fill_needs_clip, bitmap_image_fill};
use super::super::path::geometry_for;
use super::super::tree::FxgNode;
use super::image::{ImageLeaf, emit_image_special};
use super::leaf::{build_shape, emit_bitmap_clip_leaf, push_shape};
use super::state::{BitmapSlot, FxgCx, Stage, source_key};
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
    if let Some(ct) = explicit_color_transform(node) {
        return Some(ct);
    }
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    (alpha < 1.0).then_some(swf::ColorTransform {
        a_multiply: swf::Fixed8::from_f32(alpha),
        ..swf::ColorTransform::IDENTITY
    })
}

/// Explicit `<colorTransform><ColorTransform …/></colorTransform>`
/// child transform (multipliers default 1.0, offsets default 0,
/// clamped to ±255), shared by leaf and text placements.
fn explicit_color_transform(node: &FxgNode) -> Option<swf::ColorTransform> {
    let ct = node
        .children
        .iter()
        .find(|c| c.name == "colorTransform")
        .and_then(|c| c.children.iter().find(|k| k.name == "ColorTransform"))?;
    let mult = |name: &str| swf::Fixed8::from_f32(parse_f32(ct.attr(name), 1.0));
    let off = |name: &str| parse_f32(ct.attr(name), 0.0).clamp(-255.0, 255.0) as i16;
    Some(swf::ColorTransform {
        r_multiply: mult("redMultiplier"),
        g_multiply: mult("greenMultiplier"),
        b_multiply: mult("blueMultiplier"),
        a_multiply: mult("alphaMultiplier"),
        r_add: off("redOffset"),
        g_add: off("greenOffset"),
        b_add: off("blueOffset"),
        a_add: off("alphaOffset"),
    })
}

/// Resolve a shape leaf's `BitmapFill` slot/paint tuple and clip
/// fill node; `None` gates the leaf (sibling art survives).
type BitmapFillInputs<'a> = (
    Option<(u16, u32, u32)>,
    Option<BitmapSlot>,
    Option<&'a FxgNode>,
);

fn bitmap_fill_inputs<'a>(node: &'a FxgNode, cx: &mut FxgCx) -> Option<BitmapFillInputs<'a>> {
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
    // Java `placeDefineShape` clip path (`FXG2SWFTranscoder.java:880`):
    // non-repeating bitmap fills (clip mode, transformed scale)
    // split into clip sprite + image shape (+ stroke shape).
    let clip_fill = fill_node.filter(|f| bitmap_fill_needs_clip(f, cx.file_version_v1));
    let bitmap = slot.map(|s| (s.index, s.width, s.height));
    Some((bitmap, slot, clip_fill))
}

/// Lower one leaf element (`Path`/`Rect`/`Ellipse`/`Line`, or an image
/// element) to a shape placed on `stage`. Image elements are a rect of their
/// size filled with the image.
fn emit_leaf(
    node: &FxgNode,
    parent: &Transform,
    parent_alpha: f32,
    cx: &mut FxgCx,
    stage: &mut Stage,
    grid: Option<super::FxgScalingGrid>,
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
    let image_rect: FxgNode;
    let (geometry_node, image_paint, bitmap, slot, clip_fill) = if is_image {
        let slot = node
            .attr("source")
            .and_then(source_key)
            .and_then(|key| cx.define_bitmap(&key).ok());
        let Some(slot) = slot else {
            cx.gates.push(FxgGate {
                element: "BitmapImage",
                reason: "BitmapImage source is missing, unresolvable, or undecodable; the image is not emitted",
            });
            return Ok(());
        };
        let color_transform = leaf_color_transform(node, parent_alpha, invisible);
        // Java `bitmap()` dispatch (`FXG2SWFTranscoder.java:251-310`):
        // invisible solid rect, 9-sliced shape, or clip sprite tree;
        // anything else is the plain display-size rect.
        match emit_image_special(
            node,
            &slot,
            &t,
            parent_alpha,
            color_transform,
            cx,
            stage,
            grid,
            invisible,
        )? {
            ImageLeaf::Handled => return Ok(()),
            ImageLeaf::Plain(rect) => image_rect = rect,
        }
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
        match bitmap_fill_inputs(node, cx) {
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
            &t,
            parent_alpha,
            color_transform,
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
    stage.push_cx(FxgTarget::Shape(index), &t, parent_alpha, color_transform);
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
    // Reference layout: a group is its own frameless DefineSprite.
    // Children place relative to the group origin; the group's
    // transform and alpha ride on its placement in the parent.
    let local = Transform::from_attrs(&node.attrs);
    let t = parent.then(&local);
    let alpha = parent_alpha * parse_f32(node.attr("alpha"), 1.0);
    // Scale-grid context for children (`GroupNode.addChild`
    // snapshots the group's context, `GroupNode.java:85`):
    // a definition's content group contributes none
    // (`GroupDefinitionNode.addChild` sets no parent context).
    let own_grid = super::scaling_grid_of(node);
    let child_grid = if in_definition {
        None
    } else {
        own_grid.or(grid)
    };
    let identity = Transform::default();
    let mut inner = Stage::default();
    for child in &node.children {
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
        if node.attr("visible") == Some("false") {
            stage.push_cx(
                FxgTarget::Group(index),
                &t,
                alpha,
                Some(swf::ColorTransform {
                    a_multiply: swf::Fixed8::from_f32(0.0),
                    ..swf::ColorTransform::IDENTITY
                }),
            );
        } else {
            stage.push(FxgTarget::Group(index), &t, alpha);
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
            emit_leaf(node, parent, parent_alpha, cx, stage, grid)?;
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
            // frameless sprite for the element. Its placement uses the
            // Flex text graphic context, which drops the node's own
            // x/y/scale/rotation/blendMode/alpha
            // (`FlexTextGraphicNode.java:100-136`,
            // `FlexRichTextNode.java:78-94`): parent transform only,
            // no blend byte, explicit color transform only.
            let index = cx.groups.len();
            cx.groups.push(FxgGroup::default());
            cx.order.push(FxgPiece::Group(index));
            stage.push_text(
                FxgTarget::Group(index),
                parent,
                explicit_color_transform(node),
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
                // Definition content inline at the use site is still
                // Java `GroupDefinitionNode` content: no scale-grid
                // context reaches its children.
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
