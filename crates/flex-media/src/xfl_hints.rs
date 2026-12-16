#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "arc-length tables are small; fractions stay within [0, 1]"
)]
//! Hint-guided morph resampling (Phoenix `pairSegment` rule):
//! hints snap to contours and pair them bijectively (every
//! contour hint-covered; Phoenix's fill/area leftover pairing
//! is not attempted), become arc-length fraction knots per
//! pair; outlines cut at the union of anchor fractions and
//! knots; curve parts split at their midpoint. Bounded:
//! closed contours only, identity shape matrices, matching
//! styles, hints snapped within 2px (40 twips).

use crate::xfl_measure::{Measured, Piece, outline_pieces, piece_point, split_quad, wrap01};
use crate::xfl_morph::interpolate_segment;
use crate::xfl_tween::lerp;
use flex_xfl::{EdgeSegment, ElementKind, MorphHint, ShapeEdge, ShapeInterior, TimelineElement};

/// Max hint-to-outline snap distance (2px, anicraft SNAP).
const SNAP_TWIPS: f64 = 40.0;

/// Knot fractions plus the first hint's offsets on each outline.
type KnotMap = (Vec<(f64, f64)>, f64, f64);

/// Resolved contour pairs: (start edge, end edge, fractions).
type ContourPairs = Vec<(usize, usize, Vec<(f64, f64)>)>;

/// Hint knots from snapped fraction pairs: sorted by start
/// fraction, rebased at the first hint (offsets returned),
/// strictly increasing in both coordinates — folding or
/// duplicate hints gate.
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

/// Measured outline per edge (closed, single-contour each).
fn contour_measures(interior: &ShapeInterior) -> Option<Vec<Measured>> {
    interior
        .edges
        .iter()
        .map(|edge| outline_pieces(edge).map(Measured::new))
        .collect()
}

/// Nearest contour to `p`: (contour index, fraction, distance).
fn nearest_contour(measured: &[Measured], p: (f64, f64)) -> Option<(usize, f64, f64)> {
    measured
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let (u, d) = m.nearest(p);
            (i, u, d)
        })
        .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
}

/// Snap every hint to its nearest contours on both sides:
/// (start contour, end contour, start fraction, end fraction).
fn snapped_pairs(
    ma: &[Measured],
    mb: &[Measured],
    hints: &[MorphHint],
) -> Option<Vec<(usize, usize, f64, f64)>> {
    let mut out = Vec::with_capacity(hints.len());
    for hint in hints {
        let (ia, ua, da) = nearest_contour(ma, hint.start_point?)?;
        let (ib, ub, db) = nearest_contour(mb, hint.end_point?)?;
        if da > SNAP_TWIPS || db > SNAP_TWIPS {
            return None;
        }
        out.push((ia, ib, ua, ub));
    }
    Some(out)
}

/// Bijective contour pairing from snapped hints: every start
/// contour links to exactly one end contour covering all ends;
/// conflicts or uncovered contours gate. Returns pairs sorted
/// by start contour: (start, end, fraction pairs).
fn contour_pairs(
    snapped: &[(usize, usize, f64, f64)],
    count_a: usize,
    count_b: usize,
) -> Option<ContourPairs> {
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
    if by_start.len() != count_a || used_ends.len() != count_b {
        return None;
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

/// Resample both edges to paired segment lists at the cut union.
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
    let mut cuts = vec![0.0];
    for a in ma.anchors() {
        cuts.push(wrap01(a - off_a));
    }
    for b in mb.anchors() {
        cuts.push(knot_map(&knots, wrap01(b - off_b), false));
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
            off_b + knot_map(&knots, *from, true),
            off_b + knot_map(&knots, to, true),
        );
        emit_pair(&pa, &pb, &mut segs_a, &mut segs_b);
    }
    Some((segs_a, segs_b))
}

fn hinted_interiors(
    start: &TimelineElement,
    end: &TimelineElement,
) -> Option<(ShapeInterior, ShapeInterior)> {
    if start.kind != ElementKind::Shape && start.kind != ElementKind::Primitive
        || end.kind != ElementKind::Shape && end.kind != ElementKind::Primitive
    {
        return None;
    }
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
    let identity = flex_xfl::Matrix2d::default();
    if s.matrix.unwrap_or_default() != identity
        || e.matrix.unwrap_or_default() != identity
        || s.fills != e.fills
        || s.strokes != e.strokes
        || s.edges.is_empty()
        || e.edges.is_empty()
    {
        return None;
    }
    Some(((*s).clone(), (*e).clone()))
}

/// Resolve hinted contour pairs with per-pair style equality:
/// (start edge, end edge, snapped fractions) sorted by start.
fn resolve_pairs(
    s: &ShapeInterior,
    e: &ShapeInterior,
    hints: &[MorphHint],
) -> Option<ContourPairs> {
    let ma = contour_measures(s)?;
    let mb = contour_measures(e)?;
    let snapped = snapped_pairs(&ma, &mb, hints)?;
    let pairs = contour_pairs(&snapped, ma.len(), mb.len())?;
    for (ia, ib, _) in &pairs {
        let (ea, eb) = (&s.edges[*ia], &e.edges[*ib]);
        if !ea.decodable
            || !eb.decodable
            || ea.alternate != eb.alternate
            || ea.fill_style_0 != eb.fill_style_0
            || ea.fill_style_1 != eb.fill_style_1
            || ea.stroke_style != eb.stroke_style
        {
            return None;
        }
    }
    Some(pairs)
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
    let (s, e) = hinted_interiors(start, end)?;
    for (ia, ib, fractions) in resolve_pairs(&s, &e, hints)? {
        resample_pair(&s.edges[ia], &e.edges[ib], &fractions)?;
    }
    Some(())
}

/// Synthetic hinted element for an intermediate span frame.
pub(crate) fn hinted_element(
    start: &TimelineElement,
    end: &TimelineElement,
    progress: f64,
    hints: &[MorphHint],
) -> Option<&'static TimelineElement> {
    let (s, e) = hinted_interiors(start, end)?;
    let pairs = resolve_pairs(&s, &e, hints)?;
    let mut element = start.clone();
    let mut interior = s;
    for (ia, ib, fractions) in &pairs {
        let (segs_a, segs_b) = resample_pair(&interior.edges[*ia], &e.edges[*ib], fractions)?;
        interior.edges[*ia].segments = segs_a
            .iter()
            .zip(&segs_b)
            .map(|(a, b)| interpolate_segment(a, b, progress))
            .collect();
    }
    element.shape = Some(Box::new(interior));
    Some(Box::leak(Box::new(element)))
}
