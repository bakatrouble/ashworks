#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]
use super::classify::{parse_f32, FxgGate};
use super::paint::{lower_segments, paint_for};
use super::path::geometry_for;
use super::tree::{parse_fxg_tree, FxgNode};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Emission: FXG → DefineShape bodies + placements + definition sprites
// ---------------------------------------------------------------------------

/// Placement of one piece (shape or group sprite) inside a sprite.
#[derive(Debug, Clone)]
pub struct FxgPlacement {
    pub depth: u16,
    pub matrix: swf::Matrix,
    pub alpha: Option<f32>,
    pub target: FxgTarget,
}

/// What a placement puts on stage: an index into the owning sprite's
/// `shapes` or `groups`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxgTarget {
    Shape(usize),
    Group(usize),
}

/// A `Group` lowered to its own frameless `DefineSprite` (reference layout:
/// children placed inside, the group placed in its parent).
#[derive(Debug, Clone, Default)]
pub struct FxgGroup {
    pub placements: Vec<FxgPlacement>,
}

/// Definition order of a sprite's shapes and groups: the transcoder defines
/// each leaf shape and each group sprite as it finishes it, so children
/// precede the group that places them and the root sprite comes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxgPiece {
    Shape(usize),
    Group(usize),
}

/// Owned SWF-side sprite build for one graphic/definition.
#[derive(Debug, Clone, Default)]
pub struct FxgSwfSprite {
    pub shapes: Vec<swf::Shape>,
    pub groups: Vec<FxgGroup>,
    pub order: Vec<FxgPiece>,
    /// Placements on the sprite's own stage (the root sprite's display list).
    pub placements: Vec<FxgPlacement>,
    pub gates: Vec<FxgGate>,
}

/// Full transcode: main graphic sprite plus one sprite per `Definition`.
#[derive(Debug, Clone, Default)]
pub struct FxgSwf {
    pub main: FxgSwfSprite,
    pub definitions: Vec<(String, FxgSwfSprite)>,
}

/// Lower one FXG document to SWF shapes (mirrors `svg_to_swf`).
///
/// `shape_id_base` numbers the emitted shapes. `Definition` bodies lower
/// into `definitions` (one sprite each); uses inline them at the use
/// transform.
pub fn fxg_to_swf(bytes: &[u8], shape_id_base: u16) -> Result<FxgSwf, String> {
    let root = parse_fxg_tree(bytes)?;
    if root.name != "Graphic" {
        return Err(format!("expected FXG Graphic root, saw {}", root.name));
    }
    let mut defs: HashMap<String, Vec<FxgNode>> = HashMap::new();
    for child in &root.children {
        if child.name == "Library" {
            for def in &child.children {
                if def.name == "Definition" {
                    if let Some(name) = def.attr("name") {
                        defs.insert(name.to_string(), def.children.clone());
                    }
                }
            }
        }
    }
    let identity = Transform::default();
    let mut cx = FxgCx::new(shape_id_base);
    let mut stage = Stage::default();
    for child in &root.children {
        if child.name == "Library" || child.name == "Private" || child.name == "metadata" {
            continue;
        }
        emit_node(child, &identity, 1.0, &defs, &mut cx, &mut stage, 0)?;
    }
    let mut out = FxgSwf {
        main: cx.finish(std::mem::take(&mut stage.placements)),
        definitions: Vec::new(),
    };
    // Definitions lower in sorted-name order (deterministic).
    let mut shape_id = out.main.shapes.len() as u16 + shape_id_base;
    let mut names: Vec<String> = defs.keys().cloned().collect();
    names.sort();
    for name in names {
        let mut dcx = FxgCx::new(shape_id);
        let mut dstage = Stage::default();
        if let Some(children) = defs.get(&name) {
            for child in children {
                emit_node(child, &identity, 1.0, &defs, &mut dcx, &mut dstage, 0)?;
            }
        }
        shape_id = dcx.shape_id;
        out.definitions
            .push((name, dcx.finish(std::mem::take(&mut dstage.placements))));
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Transform {
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
    rot_deg: f32,
}

impl Default for Transform {
    /// Identity: no translation, unit scale, no rotation. (A derived
    /// `Default` would zero the scales and collapse every emitted shape
    /// to a point; `from_attrs` and `is_identity` both assume unit scale.)
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot_deg: 0.0,
        }
    }
}

impl Transform {
    pub(crate) fn from_attrs(attrs: &[(String, String)]) -> Self {
        let get = |k: &str| {
            attrs
                .iter()
                .find(|(key, _)| key == k)
                .and_then(|(_, v)| v.parse::<f32>().ok())
        };
        Self {
            tx: get("x").unwrap_or(0.0),
            ty: get("y").unwrap_or(0.0),
            sx: get("scaleX").unwrap_or(1.0),
            sy: get("scaleY").unwrap_or_else(|| get("scaleX").unwrap_or(1.0)),
            rot_deg: get("rotation").unwrap_or(0.0),
        }
    }

    #[allow(
        clippy::float_cmp,
        reason = "exact identity fast-path: fields only ever hold exact defaults (0.0/1.0) or decimal attr parses; near-identity still emits a correct explicit matrix"
    )]
    fn is_identity(&self) -> bool {
        self.tx == 0.0 && self.ty == 0.0 && self.sx == 1.0 && self.sy == 1.0 && self.rot_deg == 0.0
    }

    /// Point transform: T · R · S (matches FXG/Flex placement semantics).
    pub(crate) fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let (mut px, mut py) = (x * self.sx, y * self.sy);
        if self.rot_deg != 0.0 {
            let radians = self.rot_deg.to_radians();
            let (cos, sin) = (radians.cos(), radians.sin());
            (px, py) = (px * cos - py * sin, px * sin + py * cos);
        }
        (px + self.tx, py + self.ty)
    }

    fn then(&self, child: &Transform) -> Transform {
        // Compose parent ∘ child on points: apply child first.
        // Approximate rotation/scale composition by folding the child's
        // translation through the parent and multiplying scales/rotations
        // (exact for the axis-aligned fixtures; rotation+nonuniform-scale
        // mixes are a documented approximation).
        let (tx, ty) = self.apply(child.tx, child.ty);
        Transform {
            tx,
            ty,
            sx: self.sx * child.sx,
            sy: self.sy * child.sy,
            rot_deg: self.rot_deg + child.rot_deg,
        }
    }

    pub(crate) fn matrix(&self) -> swf::Matrix {
        let r = self.rot_deg.to_radians();
        let (c, s) = (r.cos(), r.sin());
        swf::Matrix {
            a: swf::Fixed16::from_f32(c * self.sx),
            b: swf::Fixed16::from_f32(s * self.sx),
            c: swf::Fixed16::from_f32(-s * self.sy),
            d: swf::Fixed16::from_f32(c * self.sy),
            tx: swf::Twips::new((self.tx * 20.0).round() as i32),
            ty: swf::Twips::new((self.ty * 20.0).round() as i32),
        }
    }
}

/// Per-sprite lowering state: shape ids, groups, definition order and gates.
struct FxgCx {
    shape_id: u16,
    shapes: Vec<swf::Shape>,
    groups: Vec<FxgGroup>,
    order: Vec<FxgPiece>,
    gates: Vec<FxgGate>,
}

impl FxgCx {
    fn new(shape_id: u16) -> Self {
        Self {
            shape_id,
            shapes: Vec::new(),
            groups: Vec::new(),
            order: Vec::new(),
            gates: Vec::new(),
        }
    }

    fn finish(self, placements: Vec<FxgPlacement>) -> FxgSwfSprite {
        FxgSwfSprite {
            shapes: self.shapes,
            groups: self.groups,
            order: self.order,
            placements,
            gates: self.gates,
        }
    }
}

/// One container's display list: placements plus the next free depth.
#[derive(Default)]
struct Stage {
    placements: Vec<FxgPlacement>,
    depth: u16,
}

impl Stage {
    fn push(&mut self, target: FxgTarget, t: &Transform, alpha: f32) {
        self.depth += 1;
        self.placements.push(FxgPlacement {
            depth: self.depth,
            matrix: if t.is_identity() {
                swf::Matrix::default()
            } else {
                t.matrix()
            },
            alpha: (alpha < 1.0).then_some(alpha),
            target,
        });
    }
}

fn emit_node(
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
            for child in &node.children {
                emit_node(child, &identity, 1.0, defs, cx, &mut inner, nest + 1)?;
            }
            if !inner.placements.is_empty() {
                let index = cx.groups.len();
                cx.groups.push(FxgGroup {
                    placements: inner.placements,
                });
                cx.order.push(FxgPiece::Group(index));
                stage.push(FxgTarget::Group(index), &t, alpha);
            }
        }
        "Path" | "Rect" | "Ellipse" | "Line" => {
            let local = Transform::from_attrs(&node.attrs);
            let t = parent.then(&local);
            // A `BitmapFill` needs the image embed pipeline (not wired here):
            // gate that leaf and keep the sibling art, like the other gates.
            let paint = match paint_for(node) {
                Ok(paint) => paint,
                Err(message) if message.starts_with("BitmapFill") => {
                    cx.gates.push(FxgGate {
                        element: "BitmapFill",
                        reason: "BitmapFill needs the embed pipeline (source= + mime); the bitmap-filled leaf is not emitted",
                    });
                    return Ok(());
                }
                Err(message) => return Err(message),
            };
            let segs = geometry_for(node)?;
            // Shape records stay in the element's own space; position,
            // scale and rotation live in the placement matrix.
            if let Some(shape) = lower_segments(&segs, &Transform::default(), paint, cx.shape_id) {
                let index = cx.shapes.len();
                cx.shapes.push(shape);
                cx.order.push(FxgPiece::Shape(index));
                cx.shape_id += 1;
                stage.push(FxgTarget::Shape(index), &t, parent_alpha);
            }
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
        "BitmapImage" | "BitmapGraphic" => {
            cx.gates.push(FxgGate {
                element: "BitmapImage",
                reason: "external-source BitmapImage needs the embed pipeline (source= + mime); FXGTranscoder resolves it to a bitmap fill at link time",
            });
        }
        "RichText" | "TextGraphic" => {
            cx.gates.push(FxgGate {
                element: "text",
                reason: "FXG text lowers through generated RichText/TextGraphic AS3 wrappers (FlexFXG2SWFTranscoder), never inline DefineShape text",
            });
        }
        "mask" | "filters" => {
            cx.gates.push(FxgGate {
                element: "mask",
                reason: "FXG masks/filters shell to AS3 in FlexFXG2SWFTranscoder (alpha/luminosity masks, PixelBender blends), no DefineShape equivalent",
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
