//! Leftover contour pairing for hinted morphs (Phoenix
//! `buildMorph`): hint-linked pairs first, then uncovered
//! contours grouped by effective fill + winding sign +
//! stroke, stable-sorted by |signed area| descending and
//! zipped; group extras grow/shrink from their middle
//! (`pointOutline`) instead of pairing.

use crate::xfl_hints::{hint_links, resample_core, snapped_pairs};
use crate::xfl_leaves::{hinted_leaves, leaf_layout};
use crate::xfl_measure::{Measured, outline_pieces, split_quad};
use flex_xfl::{EdgeSegment, MorphHint, ShapeEdge, ShapeInterior, TimelineElement};

/// Leftover grouping key: (leaf, effective fill, negative area, stroke).
type GroupKey = (usize, u16, bool, u16);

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
fn leftover_key(leaf: usize, edge: &ShapeEdge, area: f64) -> GroupKey {
    let (fill, negative) = if edge.fill_style_1 != 0 {
        (edge.fill_style_1, area < 0.0)
    } else if edge.fill_style_0 != 0 {
        (edge.fill_style_0, area > 0.0)
    } else {
        (0, area < 0.0)
    };
    (leaf, fill, negative, edge.stroke_style)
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

fn edge_at<'x>(
    leaves: &'x [ShapeInterior],
    layout: &crate::xfl_leaves::LeafLayout,
    global: usize,
) -> &'x ShapeEdge {
    let (leaf, edge) = layout.locate(global);
    &leaves[leaf].edges[edge]
}

/// Resolve all contour plans over flattened leaf contours:
/// hint-linked pairs first (bijective global indices, same
/// leaf on both sides), then leftover contours grouped by
/// `leftover_key` within their leaf, stable-sorted by
/// |area| descending and zipped; extras shrink/grow.
pub(crate) fn resolve_plans(
    s: &[ShapeInterior],
    e: &[ShapeInterior],
    hints: &[MorphHint],
) -> Option<Vec<PairPlan>> {
    use std::collections::{BTreeMap, BTreeSet};
    let la = leaf_layout(s)?;
    let lb = leaf_layout(e)?;
    let snapped = snapped_pairs(&la.measures, &la.inv, &lb.measures, &lb.inv, hints)?;
    let linked = hint_links(&snapped)?;
    let mut plans: Vec<PairPlan> = Vec::new();
    let mut used_a: BTreeSet<usize> = BTreeSet::new();
    let mut used_b: BTreeSet<usize> = BTreeSet::new();
    for (ia, ib, fractions) in linked {
        if la.leaf_of[ia] != lb.leaf_of[ib]
            || !styles_match(edge_at(s, &la, ia), edge_at(e, &lb, ib))
        {
            return None;
        }
        used_a.insert(ia);
        used_b.insert(ib);
        plans.push(PairPlan::Hinted { ia, ib, fractions });
    }
    let mut groups: BTreeMap<GroupKey, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (gi, leaf) in s.iter().enumerate() {
        for (ei, edge) in leaf.edges.iter().enumerate() {
            let global = la.starts[gi] + ei;
            if !used_a.contains(&global) {
                groups
                    .entry(leftover_key(gi, edge, la.measures[global].signed_area()))
                    .or_default()
                    .0
                    .push(global);
            }
        }
    }
    for (gi, leaf) in e.iter().enumerate() {
        for (ei, edge) in leaf.edges.iter().enumerate() {
            let global = lb.starts[gi] + ei;
            if !used_b.contains(&global) {
                groups
                    .entry(leftover_key(gi, edge, lb.measures[global].signed_area()))
                    .or_default()
                    .1
                    .push(global);
            }
        }
    }
    for (_, (a_list, b_list)) in groups {
        let mut a_list = a_list;
        let mut b_list = b_list;
        a_list.sort_by(|x, y| {
            la.measures[*y]
                .signed_area()
                .abs()
                .partial_cmp(&la.measures[*x].signed_area().abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        b_list.sort_by(|x, y| {
            lb.measures[*y]
                .signed_area()
                .abs()
                .partial_cmp(&lb.measures[*x].signed_area().abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for i in 0..a_list.len().max(b_list.len()) {
            match (a_list.get(i), b_list.get(i)) {
                (Some(&ia), Some(&ib)) => {
                    if !styles_match(edge_at(s, &la, ia), edge_at(e, &lb, ib)) {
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

/// Validate an unhinted automatic pair: contours pair as
/// leftovers (or grow/shrink extras) under the leaf gates.
pub(crate) fn validate_automatic_pair(
    start: &TimelineElement,
    end: &TimelineElement,
) -> Option<()> {
    let (s_leaves, e_leaves) = hinted_leaves(start, end)?;
    let la = leaf_layout(&s_leaves)?;
    let lb = leaf_layout(&e_leaves)?;
    for plan in resolve_plans(&s_leaves, &e_leaves, &[])? {
        match plan {
            PairPlan::Leftover { ia, ib } => {
                let (leaf_a, edge_a) = la.locate(ia);
                let (leaf_b, edge_b) = lb.locate(ib);
                resample_unhinted(
                    &s_leaves[leaf_a].edges[edge_a],
                    &e_leaves[leaf_b].edges[edge_b],
                )?;
            }
            PairPlan::Shrink { ia } => {
                let (leaf, edge) = la.locate(ia);
                resample_degenerate(
                    &s_leaves[leaf].edges[edge],
                    crate::xfl_measure::middle_of(&la.measures[ia]),
                )?;
            }
            PairPlan::Grow { ib } => {
                let (leaf, edge) = lb.locate(ib);
                resample_degenerate(
                    &e_leaves[leaf].edges[edge],
                    crate::xfl_measure::middle_of(&lb.measures[ib]),
                )?;
            }
            PairPlan::Hinted { .. } => return None,
        }
    }
    Some(())
}
