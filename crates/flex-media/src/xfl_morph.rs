//! Shape-morph tween halves of `xfl_tween`: identical-structure
//! validation and point-wise outline interpolation for
//! `shape`/`classic` spans on shapes/groups (Flash bakes
//! per-frame outlines; correspondence is by index, as in
//! FFDec `MorphShapeTween`'s equal curve counts/kinds).

use crate::xfl_tween::lerp;
use flex_xfl::{EdgeSegment, ElementKind, ShapeInterior, TimelineElement};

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
    if s.matrix.unwrap_or_default() != e.matrix.unwrap_or_default()
        || s.fills != e.fills
        || s.strokes != e.strokes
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

pub(crate) fn interpolate_segment(start: &EdgeSegment, end: &EdgeSegment, p: f64) -> EdgeSegment {
    let point = |s: f64, e: f64| lerp(s, e, p);
    match (start, end) {
        (EdgeSegment::MoveTo(x0, y0), EdgeSegment::MoveTo(x1, y1)) => {
            EdgeSegment::MoveTo(point(*x0, *x1), point(*y0, *y1))
        }
        (EdgeSegment::LineTo(x0, y0), EdgeSegment::LineTo(x1, y1)) => {
            EdgeSegment::LineTo(point(*x0, *x1), point(*y0, *y1))
        }
        (EdgeSegment::CurveTo(cx0, cy0, x0, y0), EdgeSegment::CurveTo(cx1, cy1, x1, y1)) => {
            EdgeSegment::CurveTo(
                point(*cx0, *cx1),
                point(*cy0, *cy1),
                point(*x0, *x1),
                point(*y0, *y1),
            )
        }
        _ => *start,
    }
}

/// Morph one interior: cloned styles/matrix (validated equal),
/// every segment point lerped between the keys.
fn interpolate_interior(start: &ShapeInterior, end: &ShapeInterior, p: f64) -> ShapeInterior {
    let mut interior = start.clone();
    for (edge, end_edge) in interior.edges.iter_mut().zip(&end.edges) {
        edge.segments = edge
            .segments
            .iter()
            .zip(&end_edge.segments)
            .map(|(s, e)| interpolate_segment(s, e, p))
            .collect();
    }
    interior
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
            )));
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
