#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "arc-length tables are small; fractions stay within [0, 1]"
)]
//! Hint-guided morph resampling (Phoenix `pairSegment` rule):
//! hints snap to contours, pair bijectively, and become
//! arc-length fraction knots per pair; outlines cut at the
//! union of anchors and knots, curve parts split at midpoints.
//! Bounded: closed contours, invertible matrices, snapped hints.

use crate::xfl_leaves::{hinted_leaves, leaf_layout, lerp_segments, plan_matrices};
use crate::xfl_leftover::PairPlan;
use crate::xfl_measure::{Measured, Piece, outline_pieces, piece_point, split_quad, wrap01};
use crate::xfl_tween::lerp;
use flex_xfl::{EdgeSegment, ElementKind, MorphHint, ShapeEdge, TimelineElement};

/// Max hint snap distance (2px, anicraft SNAP).
const SNAP_TWIPS: f64 = 40.0;

/// Knot fractions plus offsets on each outline.
type KnotMap = (Vec<(f64, f64)>, f64, f64);

/// Resolved contour pairs: (start edge, end edge, fractions).
type ContourPairs = Vec<(usize, usize, Vec<(f64, f64)>)>;

/// Hint knots from snapped fractions (rebased, strictly
/// increasing in both coordinates; folding hints gate).
fn build_knots(pairs_in: &[(f64, f64)]) -> Option<KnotMap> {
    let mut pairs: Vec<(f64, f64)> = pairs_in.to_vec();
    pairs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    let (off_a, off_b) = pairs.first().copied()?;
    let mut knots = vec![(0.0, 0.0)];
    let mut prev = (0.0, 0.0);
    for (i, (ua, ub)) in pairs.iter().enumerate() {
        if i == 0 {
            continue; // The first hint rebases to (0,0): the anchor.
        }
        let x = wrap01(ua - off_a);
        let y = wrap01(ub - off_b);
        if x <= prev.0 + 1e-6 || y <= prev.1 + 1e-6 || x >= 1.0 - 1e-6 || y >= 1.0 - 1e-6 {
            return None;
        }
        knots.push((x, y));
        prev = (x, y);
    }
    knots.push((1.0, 1.0));
    Some((knots, off_a, off_b))
}

/// Nearest contour to `p`: (contour index, fraction, distance).
/// Vertex-first: an exact piece-start anchor at no greater
/// distance than the continuous candidate wins (authored
/// hints are vertex points; the sampled search can converge
/// onto a neighboring branch of a folded outline).
fn nearest_contour(
    measured: &[Measured],
    inv: &[flex_xfl::Matrix2d],
    p: (f64, f64),
) -> Option<(usize, f64, f64)> {
    measured
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let local = crate::xfl_morph::apply_matrix(&inv[i], p);
            let (u, d) = m.nearest(local);
            let (uv, dv) = m.nearest_vertex(local);
            let (u, d) = if dv <= d { (uv, dv) } else { (u, d) };
            (i, u, d)
        })
        .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
}

/// Snap hints to nearest contours (document points mapped
/// to each contour's local space by its inverse, Phoenix `local()`).
pub(crate) fn snapped_pairs(
    ma: &[Measured],
    inv_a: &[flex_xfl::Matrix2d],
    mb: &[Measured],
    inv_b: &[flex_xfl::Matrix2d],
    hints: &[MorphHint],
) -> Option<Vec<(usize, usize, f64, f64)>> {
    let mut out = Vec::with_capacity(hints.len());
    for hint in hints {
        let (ia, ua, da) = nearest_contour(ma, inv_a, hint.start_point?)?;
        let (ib, ub, db) = nearest_contour(mb, inv_b, hint.end_point?)?;
        if da > SNAP_TWIPS || db > SNAP_TWIPS {
            return None;
        }
        out.push((ia, ib, ua, ub));
    }
    Some(out)
}

/// Hint-linked contour pairs (conflicting links gate;
/// Phoenix skips such pairs silently).
pub(crate) fn hint_links(snapped: &[(usize, usize, f64, f64)]) -> Option<ContourPairs> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut by_start: BTreeMap<usize, (usize, Vec<(f64, f64)>)> = BTreeMap::new();
    let mut used_ends: BTreeSet<usize> = BTreeSet::new();
    for &(ia, ib, ua, ub) in snapped {
        if let Some((end, fractions)) = by_start.get_mut(&ia) {
            if *end != ib {
                return None;
            }
            fractions.push((ua, ub));
        } else {
            if !used_ends.insert(ib) {
                return None;
            }
            by_start.insert(ia, (ib, vec![(ua, ub)]));
        }
    }
    Some(
        by_start
            .into_iter()
            .map(|(ia, (ib, fractions))| (ia, ib, fractions))
            .collect(),
    )
}

/// Piecewise-linear fraction map over the knots (Phoenix toB/toA).
fn knot_map(knots: &[(f64, f64)], x: f64, forward: bool) -> f64 {
    let coord = |k: &(f64, f64)| if forward { k.0 } else { k.1 };
    let out = |k: &(f64, f64)| if forward { k.1 } else { k.0 };
    for pair in knots.windows(2) {
        let (lo, hi) = (pair[0], pair[1]);
        if x <= coord(&hi) {
            let span = coord(&hi) - coord(&lo);
            let t = if span > 0.0 {
                (x - coord(&lo)) / span
            } else {
                0.0
            };
            return lerp(out(&lo), out(&hi), t);
        }
    }
    x
}

/// Emitted segment pair for one cut interval (lines stay lines;
/// otherwise both parts split at their midpoint, lines becoming
/// midpoint-control quadratics).
fn emit_pair(pa: &Piece, pb: &Piece, segs_a: &mut Vec<EdgeSegment>, segs_b: &mut Vec<EdgeSegment>) {
    let half = |piece: &Piece| -> (Piece, Piece) {
        match piece.control {
            None => {
                let mid = piece_point(piece, 0.5);
                (
                    Piece {
                        start: piece.start,
                        control: None,
                        end: mid,
                    },
                    Piece {
                        start: mid,
                        control: None,
                        end: piece.end,
                    },
                )
            }
            Some(c) => split_quad(piece.start, c, piece.end, 0.5),
        }
    };
    let emit =
        |pa: &Piece, pb: &Piece, segs_a: &mut Vec<EdgeSegment>, segs_b: &mut Vec<EdgeSegment>| {
            let seg = |piece: &Piece| match piece.control {
                None => EdgeSegment::LineTo(piece.end.0, piece.end.1),
                Some(c) => EdgeSegment::CurveTo(c.0, c.1, piece.end.0, piece.end.1),
            };
            segs_a.push(seg(pa));
            segs_b.push(seg(pb));
        };
    if pa.control.is_none() && pb.control.is_none() {
        emit(pa, pb, segs_a, segs_b);
        return;
    }
    let (a0, a1) = half(pa);
    let (b0, b1) = half(pb);
    let quad = |piece: &Piece| -> Piece {
        if piece.control.is_none() {
            Piece {
                start: piece.start,
                control: Some(piece_point(piece, 0.5)),
                end: piece.end,
            }
        } else {
            *piece
        }
    };
    emit(&quad(&a0), &quad(&b0), segs_a, segs_b);
    emit(&quad(&a1), &quad(&b1), segs_a, segs_b);
}

/// Cut-union resample core shared by hinted and unhinted pairs.
pub(crate) fn resample_core(
    ma: &Measured,
    mb: &Measured,
    knots: &[(f64, f64)],
    off_a: f64,
    off_b: f64,
) -> (Vec<EdgeSegment>, Vec<EdgeSegment>) {
    let mut cuts = vec![0.0];
    for a in ma.anchors() {
        cuts.push(wrap01(a - off_a));
    }
    for b in mb.anchors() {
        cuts.push(knot_map(knots, wrap01(b - off_b), false));
    }
    for knot in &knots[1..knots.len() - 1] {
        cuts.push(knot.0);
    }
    cuts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let mut unique: Vec<f64> = Vec::new();
    for cut in cuts {
        if unique.last().is_none_or(|last| cut - last > 1e-7) {
            unique.push(cut);
        }
    }
    if unique.last().is_some_and(|last| 1.0 - last <= 1e-7) {
        unique.pop();
    }
    let mut segs_a = vec![EdgeSegment::MoveTo(ma.at(off_a).0, ma.at(off_a).1)];
    let mut segs_b = vec![EdgeSegment::MoveTo(mb.at(off_b).0, mb.at(off_b).1)];
    for (i, from) in unique.iter().enumerate() {
        let to = unique.get(i + 1).copied().unwrap_or(1.0);
        let pa = ma.part(off_a + from, off_a + to);
        let pb = mb.part(
            off_b + knot_map(knots, *from, true),
            off_b + knot_map(knots, to, true),
        );
        emit_pair(&pa, &pb, &mut segs_a, &mut segs_b);
    }
    (segs_a, segs_b)
}

/// Hinted resample: knots from snapped fractions.
fn resample_pair(
    edge_a: &ShapeEdge,
    edge_b: &ShapeEdge,
    fractions: &[(f64, f64)],
) -> Option<(Vec<EdgeSegment>, Vec<EdgeSegment>)> {
    let ma = Measured::new(outline_pieces(edge_a)?);
    let mb = Measured::new(outline_pieces(edge_b)?);
    if ma.total <= 0.0 || mb.total <= 0.0 {
        return None;
    }
    let (knots, off_a, off_b) = build_knots(fractions)?;
    Some(resample_core(&ma, &mb, &knots, off_a, off_b))
}

/// Validate a hinted pair (full resample dry-run gates loudly).
pub(crate) fn validate_hinted_pair(
    start: &TimelineElement,
    end: &TimelineElement,
    hints: &[MorphHint],
) -> Option<()> {
    if hints.is_empty() || hints.len() > 26 {
        return None;
    }
    let (s_leaves, e_leaves) = hinted_leaves(start, end)?;
    let la = leaf_layout(&s_leaves)?;
    let lb = leaf_layout(&e_leaves)?;
    for plan in crate::xfl_leftover::resolve_plans(&s_leaves, &e_leaves, hints)? {
        match plan {
            PairPlan::Hinted { ia, ib, fractions } => {
                resample_pair(
                    &s_leaves[la.locate(ia).0].edges[la.locate(ia).1],
                    &e_leaves[lb.locate(ib).0].edges[lb.locate(ib).1],
                    &fractions,
                )?;
            }
            PairPlan::Leftover { ia, ib } => {
                crate::xfl_leftover::resample_unhinted(
                    &s_leaves[la.locate(ia).0].edges[la.locate(ia).1],
                    &e_leaves[lb.locate(ib).0].edges[lb.locate(ib).1],
                )?;
            }
            PairPlan::Shrink { ia } => {
                crate::xfl_leftover::resample_degenerate(
                    &s_leaves[la.locate(ia).0].edges[la.locate(ia).1],
                    crate::xfl_measure::middle_of(&la.measures[ia]),
                )?;
            }
            PairPlan::Grow { ib } => {
                crate::xfl_leftover::resample_degenerate(
                    &e_leaves[lb.locate(ib).0].edges[lb.locate(ib).1],
                    crate::xfl_measure::middle_of(&lb.measures[ib]),
                )?;
            }
        }
    }
    Some(())
}

/// Synthetic hinted element (empty hints = automatic path).
pub(crate) fn hinted_element(
    start: &TimelineElement,
    end: &TimelineElement,
    progress: f64,
    hints: &[MorphHint],
) -> Option<&'static TimelineElement> {
    let (s_leaves, e_leaves) = hinted_leaves(start, end)?;
    let la = leaf_layout(&s_leaves)?;
    let lb = leaf_layout(&e_leaves)?;
    let plans = crate::xfl_leftover::resolve_plans(&s_leaves, &e_leaves, hints)?;
    let mut leaves = s_leaves;
    for plan in &plans {
        match plan {
            PairPlan::Hinted { ia, ib, fractions } => {
                let (leaf_a, edge_a) = la.locate(*ia);
                let (leaf_b, edge_b) = lb.locate(*ib);
                let (ms, me, inv_ms) = plan_matrices(&leaves, &e_leaves, leaf_a)?;
                let (segs_a, segs_b) = resample_pair(
                    &leaves[leaf_a].edges[edge_a],
                    &e_leaves[leaf_b].edges[edge_b],
                    fractions,
                )?;
                leaves[leaf_a].edges[edge_a].segments =
                    lerp_segments(&segs_a, &segs_b, &ms, &me, &inv_ms, progress);
            }
            PairPlan::Leftover { ia, ib } => {
                let (leaf_a, edge_a) = la.locate(*ia);
                let (leaf_b, edge_b) = lb.locate(*ib);
                let (ms, me, inv_ms) = plan_matrices(&leaves, &e_leaves, leaf_a)?;
                let (segs_a, segs_b) = crate::xfl_leftover::resample_unhinted(
                    &leaves[leaf_a].edges[edge_a],
                    &e_leaves[leaf_b].edges[edge_b],
                )?;
                leaves[leaf_a].edges[edge_a].segments =
                    lerp_segments(&segs_a, &segs_b, &ms, &me, &inv_ms, progress);
            }
            PairPlan::Shrink { ia } => {
                // Degenerate middle derived from the START outline:
                // express it in END local space (me^-1 . ms . middle)
                // so the lerp collapses to the document middle.
                let (leaf, edge) = la.locate(*ia);
                let (ms, me, inv_ms) = plan_matrices(&leaves, &e_leaves, leaf)?;
                let end_inv = crate::xfl_morph::invert_matrix(&me)?;
                let middle_a = crate::xfl_measure::middle_of(&la.measures[*ia]);
                let point_b = crate::xfl_morph::apply_matrix(
                    &end_inv,
                    crate::xfl_morph::apply_matrix(&ms, middle_a),
                );
                let (real, degenerate) =
                    crate::xfl_leftover::resample_degenerate(&leaves[leaf].edges[edge], point_b)?;
                leaves[leaf].edges[edge].segments =
                    lerp_segments(&real, &degenerate, &ms, &me, &inv_ms, progress);
            }
            PairPlan::Grow { ib } => {
                // Symmetric: END-derived middle expressed in START
                // local space (ms^-1 . me . middle) before the lerp.
                let (leaf, edge) = lb.locate(*ib);
                let (ms, me, inv_ms) = plan_matrices(&leaves, &e_leaves, leaf)?;
                let middle_b = crate::xfl_measure::middle_of(&lb.measures[*ib]);
                let point_a = crate::xfl_morph::apply_matrix(
                    &inv_ms,
                    crate::xfl_morph::apply_matrix(&me, middle_b),
                );
                let (real, degenerate) =
                    crate::xfl_leftover::resample_degenerate(&e_leaves[leaf].edges[edge], point_a)?;
                let mut grown = e_leaves[leaf].edges[edge].clone();
                grown.segments = lerp_segments(&degenerate, &real, &ms, &me, &inv_ms, progress);
                leaves[leaf].edges.push(grown);
            }
        }
    }
    // Styles blend per leaf (Phoenix `morphedShape`); segment
    // mutation above left each leaf's start styles intact.
    for (leaf, e_leaf) in leaves.iter_mut().zip(&e_leaves) {
        let (fills, strokes) = crate::xfl_paint::blend_styles(leaf, e_leaf, progress)?;
        leaf.fills = fills;
        leaf.strokes = strokes;
    }
    let mut element = start.clone();
    match start.kind {
        ElementKind::Group => {
            for (member, interior) in element.members.iter_mut().zip(leaves) {
                member.shape = Some(Box::new(interior));
            }
        }
        _ => {
            element.shape = Some(Box::new(leaves.into_iter().next()?));
        }
    }
    Some(Box::leak(Box::new(element)))
}
