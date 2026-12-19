//! Shape-morph tween halves of `xfl_tween`: identical-structure
//! validation and point-wise outline interpolation for
//! `shape`/`classic` spans on shapes/groups (Flash bakes
//! per-frame outlines; correspondence is by index, as in
//! FFDec `MorphShapeTween`'s equal curve counts/kinds).

use crate::xfl_decompose::RotationSpec;
use crate::xfl_tween::lerp;
use flex_xfl::{EdgeSegment, ElementKind, Matrix2d, ShapeInterior, TimelineElement};

/// Edge-pair morph compatibility: same decodability, alternate
/// flag, style refs, segment count and kinds.
fn edges_compatible(start: &flex_xfl::ShapeEdge, end: &flex_xfl::ShapeEdge) -> bool {
    start.decodable
        && end.decodable
        && start.alternate == end.alternate
        && start.fill_style_0 == end.fill_style_0
        && start.fill_style_1 == end.fill_style_1
        && start.stroke_style == end.stroke_style
        && start.segments.len() == end.segments.len()
        && start
            .segments
            .iter()
            .zip(&end.segments)
            .all(|(a, b)| same_segment_kind(a, b))
}

fn validate_interior_pair(start: &TimelineElement, end: &TimelineElement) -> Option<()> {
    let hinted = start
        .child_names
        .iter()
        .chain(&end.child_names)
        .any(|n| n == "hints");
    if hinted {
        return None;
    }
    let s = start.shape.as_deref()?;
    let e = end.shape.as_deref()?;
    if invert_matrix(&s.matrix.unwrap_or_default()).is_none()
        || invert_matrix(&e.matrix.unwrap_or_default()).is_none()
        || !crate::xfl_paint::styles_compatible(s, e)
        || s.edges.len() != e.edges.len()
    {
        return None;
    }
    s.edges
        .iter()
        .zip(&e.edges)
        .all(|(a, b)| edges_compatible(a, b))
        .then_some(())
}

/// Whether an unhinted pair keeps the identical-structure
/// indexwise path (groups included, as before).
pub(crate) fn identical_structure(start: &TimelineElement, end: &TimelineElement) -> bool {
    validate_morph_pair(start, end).is_some()
}

pub(crate) fn validate_morph_pair(start: &TimelineElement, end: &TimelineElement) -> Option<()> {
    match (&start.kind, &end.kind) {
        (ElementKind::Shape | ElementKind::Primitive, _) => validate_interior_pair(start, end),
        // Looped instance pairs (top-level handled in
        // validate_span with the frame scale attr; group
        // members recurse through here with morph-span
        // Auto/no-scale, as morph spans ignore both).
        (ElementKind::SymbolInstance, ElementKind::SymbolInstance) => {
            crate::xfl_tween::looped_self_pair(start, end, None, RotationSpec::Auto).then_some(())
        }
        (ElementKind::Group, ElementKind::Group) => {
            if start.members.len() != end.members.len()
                || start.raw_attrs.get("blendMode") != end.raw_attrs.get("blendMode")
                || start.raw_attrs.get("cacheAsBitmap") != end.raw_attrs.get("cacheAsBitmap")
            {
                return None;
            }
            start
                .members
                .iter()
                .zip(&end.members)
                .all(|(s, e)| validate_morph_pair(s, e).is_some())
                .then_some(())
        }
        _ => None,
    }
}

/// Segment-kind pair equality (morph correspondence).
fn same_segment_kind(a: &EdgeSegment, b: &EdgeSegment) -> bool {
    matches!(
        (a, b),
        (EdgeSegment::MoveTo(..), EdgeSegment::MoveTo(..))
            | (EdgeSegment::LineTo(..), EdgeSegment::LineTo(..))
            | (EdgeSegment::CurveTo(..), EdgeSegment::CurveTo(..))
    )
}

/// Apply a shape matrix (tx/ty in px) to a twip point — the
/// same convention `lower_shape` bakes with.
pub(crate) fn apply_matrix(m: &Matrix2d, p: (f64, f64)) -> (f64, f64) {
    (
        m.a * p.0 + m.c * p.1 + m.tx * 20.0,
        m.b * p.0 + m.d * p.1 + m.ty * 20.0,
    )
}

/// Inverse matrix (singular `None`; Phoenix `local()` threshold).
#[must_use]
pub(crate) fn invert_matrix(m: &Matrix2d) -> Option<Matrix2d> {
    let det = m.a * m.d - m.c * m.b;
    if det.abs() <= 1e-12 {
        return None;
    }
    let inv = Matrix2d {
        a: m.d / det,
        b: -m.b / det,
        c: -m.c / det,
        d: m.a / det,
        tx: 0.0,
        ty: 0.0,
    };
    let (ix, iy) = apply_matrix(&inv, (m.tx * 20.0, m.ty * 20.0));
    Some(Matrix2d {
        tx: -ix / 20.0,
        ty: -iy / 20.0,
        ..inv
    })
}

/// Document-space point lerp (Phoenix `morphedShape`): both
/// points to document space, lerp, back through `inv_ms`.
fn morph_point(
    ms: &Matrix2d,
    me: &Matrix2d,
    inv_ms: &Matrix2d,
    pa: (f64, f64),
    pb: (f64, f64),
    p: f64,
) -> (f64, f64) {
    let da = apply_matrix(ms, pa);
    let db = apply_matrix(me, pb);
    apply_matrix(inv_ms, (lerp(da.0, db.0, p), lerp(da.1, db.1, p)))
}

/// Matrix-aware segment interpolation (document-space rule).
pub(crate) fn interpolate_segment_m(
    ms: &Matrix2d,
    me: &Matrix2d,
    inv_ms: &Matrix2d,
    start: &EdgeSegment,
    end: &EdgeSegment,
    p: f64,
) -> EdgeSegment {
    let point = |pa: (f64, f64), pb: (f64, f64)| morph_point(ms, me, inv_ms, pa, pb, p);
    match (start, end) {
        (EdgeSegment::MoveTo(x0, y0), EdgeSegment::MoveTo(x1, y1)) => {
            let q = point((*x0, *y0), (*x1, *y1));
            EdgeSegment::MoveTo(q.0, q.1)
        }
        (EdgeSegment::LineTo(x0, y0), EdgeSegment::LineTo(x1, y1)) => {
            let q = point((*x0, *y0), (*x1, *y1));
            EdgeSegment::LineTo(q.0, q.1)
        }
        (EdgeSegment::CurveTo(cx0, cy0, x0, y0), EdgeSegment::CurveTo(cx1, cy1, x1, y1)) => {
            let c = point((*cx0, *cy0), (*cx1, *cy1));
            let q = point((*x0, *y0), (*x1, *y1));
            EdgeSegment::CurveTo(c.0, c.1, q.0, q.1)
        }
        _ => *start,
    }
}

/// Morph one interior: blended styles, start matrix; every
/// segment point lerps in document space (Phoenix rule).
fn interpolate_interior(
    start: &ShapeInterior,
    end: &ShapeInterior,
    p: f64,
) -> Option<ShapeInterior> {
    let ms = start.matrix.unwrap_or_default();
    let me = end.matrix.unwrap_or_default();
    let inv_ms = invert_matrix(&ms)?;
    let mut interior = start.clone();
    let (fills, strokes) = crate::xfl_paint::blend_styles(start, end, p)?;
    interior.fills = fills;
    interior.strokes = strokes;
    for (edge, end_edge) in interior.edges.iter_mut().zip(&end.edges) {
        edge.segments = edge
            .segments
            .iter()
            .zip(&end_edge.segments)
            .map(|(s, e)| interpolate_segment_m(&ms, &me, &inv_ms, s, e, p))
            .collect();
    }
    Some(interior)
}

/// Owned morphed element (recursive for groups).
pub(crate) fn morph_element(
    start: &TimelineElement,
    end: &TimelineElement,
    progress: f64,
) -> Option<TimelineElement> {
    let mut element = start.clone();
    match (&start.kind, &end.kind) {
        (ElementKind::Shape | ElementKind::Primitive, _) => {
            element.shape = Some(Box::new(interpolate_interior(
                start.shape.as_deref()?,
                end.shape.as_deref()?,
                progress,
            )?));
        }
        (ElementKind::Group, ElementKind::Group) => {
            let mut members = Vec::with_capacity(start.members.len());
            for (s, e) in start.members.iter().zip(&end.members) {
                members.push(morph_element(s, e, progress)?);
            }
            element.members = members;
        }
        // Instance members clone-interpolate exactly like
        // top-level instances (Auto: morph spans ignore
        // rotation attrs, as for group shapes).
        (ElementKind::SymbolInstance, ElementKind::SymbolInstance) => {
            let cloned =
                crate::xfl_tween::interpolated_element(start, end, progress, RotationSpec::Auto)?;
            return Some((*cloned).clone());
        }
        _ => return None,
    }
    Some(element)
}
