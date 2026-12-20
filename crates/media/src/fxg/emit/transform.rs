#![expect(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::classify::parse_f32;
use super::super::tree::FxgNode;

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
            // Java `GraphicContentNode`: scaleX/scaleY each default
            // to 1.0 (`GraphicContentNode.java:88,91`) — no
            // scaleY-from-scaleX fallback.
            sy: get("scaleY").unwrap_or(1.0),
            rot_deg: get("rotation").unwrap_or(0.0),
        }
    }

    #[expect(
        clippy::float_cmp,
        reason = "exact identity fast-path: fields only ever hold exact defaults (0.0/1.0) or decimal attr parses; near-identity still emits a correct explicit matrix"
    )]
    pub(super) fn is_identity(&self) -> bool {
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

    pub(super) fn then(&self, child: &Transform) -> Transform {
        // Compose parent ∘ child on points: apply child first.
        // Approximate rotation/scale composition by folding the child's
        // translation through the parent and multiplying scales/rotations
        // (exact for axis-aligned transforms; rotation+nonuniform-scale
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
            // Java `FXGMatrix.toSWFMatrix` casts `(int)(tx *
            // TWIPS_PER_PIXEL)` (`FXGMatrix.java:214-215`): truncation
            // toward zero, never rounding (61.125px -> 1222 twips).
            tx: swf::Twips::new((self.tx * 20.0) as i32),
            ty: swf::Twips::new((self.ty * 20.0) as i32),
        }
    }
}

/// Alpha-zero transform for `visible="false"` placements (Java
/// `graphicContentNode` overwrites the node's color transform).
pub(super) fn invisible_color_transform() -> swf::ColorTransform {
    swf::ColorTransform {
        a_multiply: swf::Fixed8::from_f32(0.0),
        ..swf::ColorTransform::IDENTITY
    }
}

/// Placement color transform for a leaf (Java
/// `GraphicContentNode.createGraphicContext`): explicit
/// `<colorTransform>` child wins; else the leaf `alpha` (scaled by
/// inherited `parent_alpha`) as alpha multiplier; else none.
pub(super) fn leaf_color_transform(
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

/// Explicit `<colorTransform>` child transform, shared by leaf
/// and text placements.
pub(super) fn explicit_color_transform(node: &FxgNode) -> Option<swf::ColorTransform> {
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
