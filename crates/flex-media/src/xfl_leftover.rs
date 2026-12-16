//! Leftover contour pairing for hinted morphs (Phoenix
//! `buildMorph`): hint-linked pairs first, then uncovered
//! contours grouped by effective fill + winding sign +
//! stroke, stable-sorted by |signed area| descending and
//! zipped; group extras grow/shrink from their middle
//! (`pointOutline`) instead of pairing.

use crate::xfl_hints::{
    contour_measures, hint_links, hinted_interiors, resample_core, snapped_pairs,
};
use crate::xfl_measure::{Measured, outline_pieces, split_quad};
use flex_xfl::{EdgeSegment, MorphHint, ShapeEdge, ShapeInterior, TimelineElement};

/// Leftover grouping key: (effective fill, negative area, stroke).
type GroupKey = (u16, bool, u16);

/// How one contour pair morphs (Phoenix `buildMorph` order:
/// hint-linked first, then leftovers by group).
pub(crate) enum PairPlan {
    Hinted {
        ia: usize,
        ib: usize,
        fractions: Vec<(f64, f64)>,
    },
    Leftover {
        ia: usize,
        ib: usize,
    },
    Shrink {
        ia: usize,
    },
    Grow {
        ib: usize,
    },
}

/// Leftover grouping key (Phoenix fillKey adapted to combined
/// edges): effective fill index, winding sign, stroke index.
/// The effective sign flips for fill0-side contours (Phoenix
/// reverses those pieces into the fill outline).
fn leftover_key(edge: &ShapeEdge, area: f64) -> (u16, bool, u16) {
    let (fill, negative) = if edge.fill_style_1 != 0 {
        (edge.fill_style_1, area < 0.0)
    } else if edge.fill_style_0 != 0 {
        (edge.fill_style_0, area > 0.0)
    } else {
        (0, area < 0.0)
    };
    (fill, negative, edge.stroke_style)
}

/// Pair style equality for hinted/leftover pairs.
fn styles_match(a: &ShapeEdge, b: &ShapeEdge) -> bool {
    a.decodable
        && b.decodable
        && a.alternate == b.alternate
        && a.fill_style_0 == b.fill_style_0
        && a.fill_style_1 == b.fill_style_1
        && a.stroke_style == b.stroke_style
}

/// Resolve all contour plans: hint-linked pairs first
/// (bijective, conflicts gate), then leftover contours grouped
/// by `leftover_key`, stable-sorted by |area| descending and
/// zipped; group extras shrink/grow from their middle.
pub(crate) fn resolve_plans(
    s: &ShapeInterior,
    e: &ShapeInterior,
    hints: &[MorphHint],
) -> Option<Vec<PairPlan>> {
    use std::collections::{BTreeMap, BTreeSet};
    let ma = contour_measures(s)?;
    let mb = contour_measures(e)?;
    let inv_a = crate::xfl_morph::invert_matrix(&s.matrix.unwrap_or_default())?;
    let inv_b = crate::xfl_morph::invert_matrix(&e.matrix.unwrap_or_default())?;
    let snapped = snapped_pairs(&ma, &mb, hints, &inv_a, &inv_b)?;
    let linked = hint_links(&snapped)?;
    let mut plans: Vec<PairPlan> = Vec::new();
    let mut used_a: BTreeSet<usize> = BTreeSet::new();
    let mut used_b: BTreeSet<usize> = BTreeSet::new();
    for (ia, ib, fractions) in linked {
        if !styles_match(&s.edges[ia], &e.edges[ib]) {
            return None;
        }
        used_a.insert(ia);
        used_b.insert(ib);
        plans.push(PairPlan::Hinted { ia, ib, fractions });
    }
    let mut groups: BTreeMap<GroupKey, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (i, edge) in s.edges.iter().enumerate() {
        if !used_a.contains(&i) {
            groups
                .entry(leftover_key(edge, ma[i].signed_area()))
                .or_default()
                .0
                .push(i);
        }
    }
    for (i, edge) in e.edges.iter().enumerate() {
        if !used_b.contains(&i) {
            groups
                .entry(leftover_key(edge, mb[i].signed_area()))
                .or_default()
                .1
                .push(i);
        }
    }
    for (_, (a_list, b_list)) in groups {
        let mut a_list = a_list;
        let mut b_list = b_list;
        a_list.sort_by(|x, y| {
            ma[*y]
                .signed_area()
                .abs()
                .partial_cmp(&ma[*x].signed_area().abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        b_list.sort_by(|x, y| {
            mb[*y]
                .signed_area()
                .abs()
                .partial_cmp(&mb[*x].signed_area().abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for i in 0..a_list.len().max(b_list.len()) {
            match (a_list.get(i), b_list.get(i)) {
                (Some(&ia), Some(&ib)) => {
                    if !styles_match(&s.edges[ia], &e.edges[ib]) {
                        return None;
                    }
                    plans.push(PairPlan::Leftover { ia, ib });
                }
                (Some(&ia), None) => plans.push(PairPlan::Shrink { ia }),
                (None, Some(&ib)) => plans.push(PairPlan::Grow { ib }),
                (None, None) => {}
            }
        }
    }
    Some(plans)
}

/// Unhinted resample: identity knot map at Phoenix's automatic
/// offsets (leftmost anchor / best-match candidate).
pub(crate) fn resample_unhinted(
    edge_a: &ShapeEdge,
    edge_b: &ShapeEdge,
) -> Option<(Vec<EdgeSegment>, Vec<EdgeSegment>)> {
    let ma = Measured::new(outline_pieces(edge_a)?);
    let mb = Measured::new(outline_pieces(edge_b)?);
    if ma.total <= 0.0 || mb.total <= 0.0 {
        return None;
    }
    let (off_a, off_b) = crate::xfl_measure::unhinted_offsets(&ma, &mb);
    Some(resample_core(
        &ma,
        &mb,
        &[(0.0, 0.0), (1.0, 1.0)],
        off_a,
        off_b,
    ))
}

/// Degenerate pairing for extras (Phoenix `pointOutline`):
/// the real contour's pieces paired with the point — lines
/// stay single, quads split at the midpoint against
/// point-control quadratics. Returns (real, degenerate).
pub(crate) fn resample_degenerate(
    edge: &ShapeEdge,
    point: (f64, f64),
) -> Option<(Vec<EdgeSegment>, Vec<EdgeSegment>)> {
    let pieces = outline_pieces(edge)?;
    let first = pieces.first()?;
    let mut real = vec![EdgeSegment::MoveTo(first.start.0, first.start.1)];
    let mut degenerate = vec![EdgeSegment::MoveTo(point.0, point.1)];
    for piece in &pieces {
        match piece.control {
            None => {
                real.push(EdgeSegment::LineTo(piece.end.0, piece.end.1));
                degenerate.push(EdgeSegment::LineTo(point.0, point.1));
            }
            Some(c) => {
                let (left, right) = split_quad(piece.start, c, piece.end, 0.5);
                for half in [left, right] {
                    real.push(EdgeSegment::CurveTo(
                        half.control.unwrap_or(half.start).0,
                        half.control.unwrap_or(half.start).1,
                        half.end.0,
                        half.end.1,
                    ));
                    degenerate.push(EdgeSegment::CurveTo(point.0, point.1, point.0, point.1));
                }
            }
        }
    }
    Some((real, degenerate))
}

/// Validate an unhinted automatic pair: every contour pairs
/// as a leftover (or grow/shrink extra) under the identity-
/// matrix/style gates of `hinted_interiors`.
pub(crate) fn validate_automatic_pair(
    start: &TimelineElement,
    end: &TimelineElement,
) -> Option<()> {
    let (s, e) = hinted_interiors(start, end)?;
    let ma = contour_measures(&s)?;
    let mb = contour_measures(&e)?;
    for plan in crate::xfl_leftover::resolve_plans(&s, &e, &[])? {
        match plan {
            PairPlan::Leftover { ia, ib } => {
                crate::xfl_leftover::resample_unhinted(&s.edges[ia], &e.edges[ib])?;
            }
            PairPlan::Shrink { ia } => {
                crate::xfl_leftover::resample_degenerate(
                    &s.edges[ia],
                    crate::xfl_measure::middle_of(&ma[ia]),
                )?;
            }
            PairPlan::Grow { ib } => {
                crate::xfl_leftover::resample_degenerate(
                    &e.edges[ib],
                    crate::xfl_measure::middle_of(&mb[ib]),
                )?;
            }
            PairPlan::Hinted { .. } => return None,
        }
    }
    Some(())
}
