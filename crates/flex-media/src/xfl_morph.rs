//! Shape-morph tween halves of `xfl_tween`: identical-structure
//! validation and point-wise outline interpolation for
//! `shape`/`classic` spans on shapes/groups (Flash bakes
//! per-frame outlines; correspondence is by index, as in
//! FFDec `MorphShapeTween`'s equal curve counts/kinds).

use crate::xfl_tween::lerp;
use flex_xfl::{
    EdgeSegment, ElementKind, FillKind, FillStyleEntry, Matrix2d, ShapeInterior, StrokeStyleEntry,
    TimelineElement,
};

/// Per-kind morph compatibility for one fill/stroke paint:
/// solids blend; gradients and unknown paints must match
/// exactly (Phoenix blends equal-count gradient stops —
/// `shape_tween.cpp:76` — gated here until gradient-entry
/// None semantics are pinned).
fn paint_compatible(a: &FillKind, b: &FillKind) -> bool {
    match (a, b) {
        (FillKind::Solid { .. }, FillKind::Solid { .. }) => true,
        (FillKind::LinearGradient { .. }, FillKind::LinearGradient { .. })
        | (FillKind::RadialGradient { .. }, FillKind::RadialGradient { .. }) => a == b,
        (FillKind::Unknown(x), FillKind::Unknown(y)) => x == y,
        _ => false,
    }
}

/// Whether two interiors' style tables can morph: same
/// counts and indices, compatible paints per entry, equal
/// stroke attrs (weight may differ — it lerps).
pub(crate) fn styles_compatible(s: &ShapeInterior, e: &ShapeInterior) -> bool {
    s.fills.len() == e.fills.len()
        && s.strokes.len() == e.strokes.len()
        && s.fills
            .iter()
            .zip(&e.fills)
            .all(|(a, b)| a.index == b.index && paint_compatible(&a.fill, &b.fill))
        && s.strokes.iter().zip(&e.strokes).all(|(a, b)| {
            a.index == b.index
                && a.stroke_raw_attrs == b.stroke_raw_attrs
                && paint_compatible(&a.paint, &b.paint)
        })
}

/// Rounded byte mix (Phoenix `mixByte`, `shape_tween.cpp:31`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "value clamped to 0..=255 before casting"
)]
fn mix_byte(a: u8, b: u8, p: f64) -> u8 {
    lerp(f64::from(a), f64::from(b), p)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Blended paint: solids lerp color+alpha; identical others
/// clone the start (Phoenix `blendFillContents`).
fn blend_paint(a: &FillKind, b: &FillKind, p: f64) -> Option<FillKind> {
    match (a, b) {
        (
            FillKind::Solid {
                color: ca,
                alpha: aa,
            },
            FillKind::Solid {
                color: cb,
                alpha: ab,
            },
        ) => {
            let rgb = |c: &Option<String>| -> Option<(u8, u8, u8)> {
                match c.as_deref() {
                    None => Some((0, 0, 0)),
                    Some(hex) => crate::xfl::parse_color(hex),
                }
            };
            let color = if ca.is_none() && cb.is_none() {
                None
            } else {
                let (ra, ga, ba) = rgb(ca)?;
                let (rb, gb, bb) = rgb(cb)?;
                Some(format!(
                    "#{:02X}{:02X}{:02X}",
                    mix_byte(ra, rb, p),
                    mix_byte(ga, gb, p),
                    mix_byte(ba, bb, p)
                ))
            };
            let alpha = if aa.is_none() && ab.is_none() {
                None
            } else {
                Some(lerp(aa.unwrap_or(1.0), ab.unwrap_or(1.0), p))
            };
            Some(FillKind::Solid { color, alpha })
        }
        _ if a == b => Some(a.clone()),
        _ => None,
    }
}

/// Blended style tables (first keyframe's entries by index,
/// each blended with the end's; Phoenix `morphedShape`).
pub(crate) fn blend_styles(
    s: &ShapeInterior,
    e: &ShapeInterior,
    p: f64,
) -> Option<(Vec<FillStyleEntry>, Vec<StrokeStyleEntry>)> {
    let mut fills = Vec::with_capacity(s.fills.len());
    for (a, b) in s.fills.iter().zip(&e.fills) {
        let mut entry = a.clone();
        entry.fill = blend_paint(&a.fill, &b.fill, p)?;
        fills.push(entry);
    }
    let mut strokes = Vec::with_capacity(s.strokes.len());
    for (a, b) in s.strokes.iter().zip(&e.strokes) {
        let mut entry = a.clone();
        entry.weight = match (a.weight, b.weight) {
            (None, None) => None,
            _ => Some(lerp(a.weight.unwrap_or(1.0), b.weight.unwrap_or(1.0), p)),
        };
        entry.paint = blend_paint(&a.paint, &b.paint, p)?;
        strokes.push(entry);
    }
    Some((fills, strokes))
}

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
        || !styles_compatible(s, e)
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
    let (fills, strokes) = blend_styles(start, end, p)?;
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
        _ => return None,
    }
    Some(element)
}
