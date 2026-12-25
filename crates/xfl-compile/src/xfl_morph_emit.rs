//! Shape-tween lowering to `DefineMorphShape`/`DefineMorphShape2`:
//! pair start/end outlines (direct identical structures, hinted
//! or automatic resampling via `xfl_hints`/`xfl_leftover`),
//! lower paired interiors, validate the SWF morph style/record
//! contract, and register the morph character. Incompatible
//! spans return a reason and keep the per-frame baking fallback.

use crate::xfl_leaves::{leaf_layout, plan_matrices};
use crate::xfl_leftover::{PairPlan, resolve_plans};
use crate::xfl_morph::{invert_matrix, validate_morph_pair};
use crate::xfl_morph_shape::{
    MorphFallback, MorphFallbackReason, pair_morph_records, promote_mixed_styles, stroke_scaling,
    validate_styles,
};
use crate::xfl_sprite::Lowerer;
use ash_xfl::{
    EdgeSegment, ElementKind, Frame, MorphHint, ShapeEdge, ShapeInterior, TimelineElement,
};
use std::collections::HashMap;
use swf::{DefineMorphShape, DefineMorphShapeFlag, MorphShape, Tag};

fn edge_with_segments(edge: &ShapeEdge, segments: Vec<EdgeSegment>) -> ShapeEdge {
    let mut out = edge.clone();
    out.segments = segments;
    out
}

fn nearest_anchor(anchors: &[f64], u: f64) -> (usize, f64) {
    anchors
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let d = (u - *a).rem_euclid(1.0);
            let d = d.min(1.0 - d);
            (i, d)
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0, 1.0))
}

/// Whether authored hints only pin matching vertices in the
/// same index order (so direct index pairing is equivalent).
fn hints_match_direct(
    s_leaves: &[ShapeInterior],
    e_leaves: &[ShapeInterior],
    hints: &[MorphHint],
) -> bool {
    let Some(la) = leaf_layout(s_leaves) else {
        return false;
    };
    let Some(lb) = leaf_layout(e_leaves) else {
        return false;
    };
    let Some(snapped) =
        crate::xfl_hints::snapped_pairs(&la.measures, &la.inv, &lb.measures, &lb.inv, hints)
    else {
        return false;
    };
    let mut covered = std::collections::HashSet::new();
    for (ia, ib, ua, ub) in snapped {
        if ia != ib {
            return false;
        }
        let (va, da) = nearest_anchor(&la.measures[ia].anchors(), ua);
        let (vb, db) = nearest_anchor(&lb.measures[ib].anchors(), ub);
        if va != vb || da > 0.02 || db > 0.02 {
            return false;
        }
        covered.insert(ia);
    }
    covered.len() == la.measures.len() && covered.len() == lb.measures.len()
}

fn pair_plan_edges(
    plan: PairPlan,
    s_leaves: &[ShapeInterior],
    e_leaves: &[ShapeInterior],
    la: &crate::xfl_leaves::LeafLayout,
    lb: &crate::xfl_leaves::LeafLayout,
) -> Result<(ShapeEdge, ShapeEdge), MorphFallbackReason> {
    match plan {
        PairPlan::Hinted { ia, ib, fractions } => {
            let (leaf_a, ea) = la.locate(ia);
            let (leaf_b, eb) = lb.locate(ib);
            if leaf_a != leaf_b {
                return Err(MorphFallbackReason::PairingFailed);
            }
            let (segs_a, segs_b) = crate::xfl_hints::resample_pair(
                &s_leaves[leaf_a].edges[ea],
                &e_leaves[leaf_b].edges[eb],
                &fractions,
            )
            .ok_or(MorphFallbackReason::PairingFailed)?;
            Ok((
                edge_with_segments(&s_leaves[leaf_a].edges[ea], segs_a),
                edge_with_segments(&e_leaves[leaf_b].edges[eb], segs_b),
            ))
        }
        PairPlan::Leftover { ia, ib } => {
            let (leaf_a, ea) = la.locate(ia);
            let (leaf_b, eb) = lb.locate(ib);
            if leaf_a != leaf_b {
                return Err(MorphFallbackReason::PairingFailed);
            }
            let (segs_a, segs_b) = crate::xfl_leftover::resample_unhinted(
                &s_leaves[leaf_a].edges[ea],
                &e_leaves[leaf_b].edges[eb],
            )
            .ok_or(MorphFallbackReason::PairingFailed)?;
            Ok((
                edge_with_segments(&s_leaves[leaf_a].edges[ea], segs_a),
                edge_with_segments(&e_leaves[leaf_b].edges[eb], segs_b),
            ))
        }
        PairPlan::Shrink { ia } => {
            let (leaf, ea) = la.locate(ia);
            let (ms, me, _) = plan_matrices(s_leaves, e_leaves, leaf)
                .ok_or(MorphFallbackReason::PairingFailed)?;
            let end_inv = invert_matrix(&me).ok_or(MorphFallbackReason::PairingFailed)?;
            let middle_a = crate::xfl_measure::middle_of(&la.measures[ia]);
            let point_b = crate::xfl_morph::apply_matrix(
                &end_inv,
                crate::xfl_morph::apply_matrix(&ms, middle_a),
            );
            let (real, degenerate) =
                crate::xfl_leftover::resample_degenerate(&s_leaves[leaf].edges[ea], point_b)
                    .ok_or(MorphFallbackReason::PairingFailed)?;
            let edge = &s_leaves[leaf].edges[ea];
            Ok((
                edge_with_segments(edge, real),
                edge_with_segments(edge, degenerate),
            ))
        }
        PairPlan::Grow { ib } => {
            let (leaf, eb) = lb.locate(ib);
            let (_ms, me, inv_ms) = plan_matrices(s_leaves, e_leaves, leaf)
                .ok_or(MorphFallbackReason::PairingFailed)?;
            let middle_b = crate::xfl_measure::middle_of(&lb.measures[ib]);
            let point_a = crate::xfl_morph::apply_matrix(
                &inv_ms,
                crate::xfl_morph::apply_matrix(&me, middle_b),
            );
            let (real, degenerate) =
                crate::xfl_leftover::resample_degenerate(&e_leaves[leaf].edges[eb], point_a)
                    .ok_or(MorphFallbackReason::PairingFailed)?;
            let edge = &e_leaves[leaf].edges[eb];
            Ok((
                edge_with_segments(edge, degenerate),
                edge_with_segments(edge, real),
            ))
        }
    }
}

/// Pair one start shape interior with one end shape interior,
/// producing matched edge lists per side. Leaves retain their
/// original fills/strokes/matrices.
fn pair_interiors(
    start: &TimelineElement,
    end: &TimelineElement,
    has_hints: bool,
    hints: &[MorphHint],
) -> Result<(ShapeInterior, ShapeInterior), MorphFallbackReason> {
    if !matches!(start.kind, ElementKind::Shape | ElementKind::Primitive)
        || !matches!(end.kind, ElementKind::Shape | ElementKind::Primitive)
    {
        return Err(MorphFallbackReason::UnsupportedElement);
    }
    let s = start
        .shape
        .as_deref()
        .ok_or(MorphFallbackReason::UnsupportedElement)?;
    let e = end
        .shape
        .as_deref()
        .ok_or(MorphFallbackReason::UnsupportedElement)?;
    if invert_matrix(&s.matrix.unwrap_or_default()).is_none()
        || invert_matrix(&e.matrix.unwrap_or_default()).is_none()
        || !crate::xfl_paint::styles_compatible(s, e)
    {
        return Err(MorphFallbackReason::StyleIncompatible);
    }
    let s_leaves = vec![s.clone()];
    let e_leaves = vec![e.clone()];
    if validate_morph_pair(start, end).is_some()
        && (!has_hints || hints_match_direct(&s_leaves, &e_leaves, hints))
    {
        // Identical structures pair by index without resampling.
        return Ok((s.clone(), e.clone()));
    }
    if has_hints && hints.is_empty() {
        return Err(MorphFallbackReason::PairingFailed);
    }
    let la = leaf_layout(&s_leaves).ok_or(MorphFallbackReason::PairingFailed)?;
    let lb = leaf_layout(&e_leaves).ok_or(MorphFallbackReason::PairingFailed)?;
    let plans = resolve_plans(&s_leaves, &e_leaves, if has_hints { hints } else { &[] })
        .ok_or(MorphFallbackReason::PairingFailed)?;
    let mut start_edges: Vec<ShapeEdge> = Vec::new();
    let mut end_edges: Vec<ShapeEdge> = Vec::new();
    for plan in plans {
        let (start_edge, end_edge) = pair_plan_edges(plan, &s_leaves, &e_leaves, &la, &lb)?;
        start_edges.push(start_edge);
        end_edges.push(end_edge);
    }
    let mut start_out = s.clone();
    let mut end_out = e.clone();
    start_out.edges = start_edges;
    end_out.edges = end_edges;
    Ok((start_out, end_out))
}

impl Lowerer<'_> {
    /// Try to lower one shape-tween element pair to a
    /// `DefineMorphShape`/`DefineMorphShape2` definition.
    pub(crate) fn build_morph_char(
        &mut self,
        start: &TimelineElement,
        end: &TimelineElement,
        has_hints: bool,
        hints: &[MorphHint],
    ) -> Result<u16, MorphFallbackReason> {
        let (start_interior, end_interior) = pair_interiors(start, end, has_hints, hints)?;
        let mut start_shape = self
            .lower_shape_resolved(&start_interior, true)
            .ok_or(MorphFallbackReason::ShapeLoweringFailed)?;
        let mut end_shape = self
            .lower_shape_resolved(&end_interior, true)
            .ok_or(MorphFallbackReason::ShapeLoweringFailed)?;
        promote_mixed_styles(&mut start_shape, &mut end_shape);
        let need_v2 = validate_styles(&start_shape, &end_shape)
            .ok_or(MorphFallbackReason::MorphStyleIncompatible)?;
        let end_records = pair_morph_records(&start_shape.shape, &end_shape.shape)
            .ok_or(MorphFallbackReason::RecordLayoutMismatch)?;
        let (start_scaling, start_non_scaling) = stroke_scaling(&start_interior);
        let (end_scaling, end_non_scaling) = stroke_scaling(&end_interior);
        let mut flags = DefineMorphShapeFlag::empty();
        if start_scaling || end_scaling {
            flags |= DefineMorphShapeFlag::HAS_SCALING_STROKES;
        }
        if start_non_scaling || end_non_scaling {
            flags |= DefineMorphShapeFlag::HAS_NON_SCALING_STROKES;
        }
        let version = if need_v2 || !flags.is_empty() && start_non_scaling {
            2
        } else {
            1
        };
        let final_flags = if version == 2 {
            flags
        } else {
            DefineMorphShapeFlag::empty()
        };
        self.register_morph(DefineMorphShape {
            version,
            id: 0,
            flags: final_flags,
            start: MorphShape {
                shape_bounds: start_shape.shape_bounds,
                edge_bounds: start_shape.edge_bounds,
                fill_styles: start_shape.styles.fill_styles,
                line_styles: start_shape.styles.line_styles,
                shape: start_shape.shape,
            },
            end: MorphShape {
                shape_bounds: end_shape.shape_bounds,
                edge_bounds: end_shape.edge_bounds,
                fill_styles: end_shape.styles.fill_styles,
                line_styles: end_shape.styles.line_styles,
                shape: end_records,
            },
        })
    }

    fn register_morph(&mut self, mut morph: DefineMorphShape) -> Result<u16, MorphFallbackReason> {
        let mut probe = Vec::new();
        swf::write::write_tag(
            &Tag::DefineMorphShape(Box::new(morph.clone())),
            10,
            &mut probe,
        )
        .map_err(|_| MorphFallbackReason::SerializationFailed)?;
        let id = self
            .alloc()
            .ok_or(MorphFallbackReason::ShapeLoweringFailed)?;
        morph.id = id;
        self.defs.push(Tag::DefineMorphShape(Box::new(morph)));
        Ok(id)
    }
}

/// Lookup/build a morph char for a tween span, caching per
/// (flattened layer, start frame index, element index).
pub(crate) fn morph_for_span(
    lowerer: &mut Lowerer<'_>,
    cache: &mut HashMap<(usize, usize, usize), Option<u16>>,
    fi: usize,
    start: &Frame,
    end: &Frame,
    ei: usize,
) -> Option<u16> {
    let key = (fi, start.index, ei);
    if let Some(value) = cache.get(&key) {
        return *value;
    }
    let built = if let (Some(start_el), Some(end_el)) =
        (start.elements.get(ei), end.elements.get(ei))
    {
        match lowerer.build_morph_char(start_el, end_el, start.has_morph_hints, &start.morph_hints)
        {
            Ok(id) => Some(id),
            Err(reason) => {
                lowerer.morph_fallbacks.push(MorphFallback { reason });
                None
            }
        }
    } else {
        lowerer.morph_fallbacks.push(MorphFallback {
            reason: MorphFallbackReason::MissingEnd,
        });
        None
    };
    cache.insert(key, built);
    built
}

/// Ratio for a frame inside a morph span (0..=65535).
pub(crate) fn morph_ratio(start: &Frame, frame_index: usize) -> Option<u16> {
    let progress = crate::xfl_tween::span_progress(start, frame_index)?;
    let clamped = progress.clamp(0.0, 1.0);
    let rounded = (clamped * 65535.0).round();
    rounded.to_string().parse::<u16>().ok()
}

impl Lowerer<'_> {
    /// Insert a morph placement for one shape element.
    pub(crate) fn place_morph_element(
        element: &TimelineElement,
        character: u16,
        ratio: u16,
        depth: u16,
        active: &mut HashMap<u16, crate::xfl_place::Placement<'_>>,
    ) -> Option<()> {
        if !matches!(element.kind, ElementKind::Shape | ElementKind::Primitive) {
            return None;
        }
        let blend_mode = match crate::xfl_blend::authored_blend_mode(element) {
            crate::xfl_blend::AuthoredBlend::Gated => return None,
            crate::xfl_blend::AuthoredBlend::Absent => None,
            crate::xfl_blend::AuthoredBlend::Blend(mode) => Some(mode),
        };
        let is_bitmap_cached = match crate::xfl_blend::authored_cache_as_bitmap(element) {
            crate::xfl_blend::AuthoredCache::Gated => return None,
            crate::xfl_blend::AuthoredCache::Absent => None,
            crate::xfl_blend::AuthoredCache::Cached => Some(true),
        };
        let filters = {
            let list = crate::xfl_filters::element_filters(element)?;
            (!list.is_empty()).then_some(list)
        };
        active.insert(
            depth,
            crate::xfl_place::Placement {
                character,
                matrix: swf::Matrix::default(),
                color_transform: None,
                name: None,
                filters,
                clip_depth: None,
                blend_mode,
                is_bitmap_cached,
                ratio: Some(ratio),
            },
        );
        Some(())
    }
}
