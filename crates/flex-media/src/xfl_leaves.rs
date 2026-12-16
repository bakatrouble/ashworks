//! Leaf decomposition for group morphs: depth-1 groups pair
//! children indexwise; hints snap in document space through
//! each child's own matrix (group matrix dropped at publish,
//! as for static groups).

use crate::xfl_measure::{Measured, outline_pieces};
use flex_xfl::{EdgeSegment, ElementKind, ShapeInterior, TimelineElement};

/// Leaf shape elements of a morph element: the element itself,
/// or a depth-1 group's shape/primitive members (nested groups
/// and non-shape members gate). Group matrices are dropped at
/// publish (existing lowering), so only leaf matrices compose.
fn leaf_elements(element: &TimelineElement) -> Option<Vec<&TimelineElement>> {
    match element.kind {
        ElementKind::Shape | ElementKind::Primitive => {
            element.shape.is_some().then_some(vec![element])
        }
        ElementKind::Group => {
            let mut out = Vec::new();
            for member in &element.members {
                match member.kind {
                    ElementKind::Shape | ElementKind::Primitive if member.shape.is_some() => {
                        out.push(member);
                    }
                    _ => return None,
                }
            }
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    }
}

/// Validated leaf interiors for a hinted/automatic pair:
/// same top kind class (group vs shape), equal leaf counts,
/// per-leaf invertible matrices and matching styles.
pub(crate) fn hinted_leaves(
    start: &TimelineElement,
    end: &TimelineElement,
) -> Option<(Vec<ShapeInterior>, Vec<ShapeInterior>)> {
    if (start.kind == ElementKind::Group) != (end.kind == ElementKind::Group) {
        return None;
    }
    let la = leaf_elements(start)?;
    let lb = leaf_elements(end)?;
    if la.len() != lb.len() {
        return None;
    }
    let mut out_a = Vec::with_capacity(la.len());
    let mut out_b = Vec::with_capacity(lb.len());
    for (ea, eb) in la.iter().zip(&lb) {
        let hinted = ea
            .child_names
            .iter()
            .chain(&eb.child_names)
            .any(|n| n == "hints");
        if hinted {
            return None;
        }
        let s = ea.shape.as_deref()?;
        let e = eb.shape.as_deref()?;
        if crate::xfl_morph::invert_matrix(&s.matrix.unwrap_or_default()).is_none()
            || crate::xfl_morph::invert_matrix(&e.matrix.unwrap_or_default()).is_none()
            || s.fills != e.fills
            || s.strokes != e.strokes
            || s.edges.is_empty()
            || e.edges.is_empty()
        {
            return None;
        }
        out_a.push((*s).clone());
        out_b.push((*e).clone());
    }
    Some((out_a, out_b))
}

/// Flattened contour layout over leaf interiors: measured
/// outlines, owning leaf per contour, inverse matrix per contour.
pub(crate) struct LeafLayout {
    pub(crate) measures: Vec<Measured>,
    pub(crate) leaf_of: Vec<usize>,
    pub(crate) inv: Vec<flex_xfl::Matrix2d>,
    pub(crate) starts: Vec<usize>,
}

impl LeafLayout {
    /// (leaf index, edge index within leaf) for a global contour.
    pub(crate) fn locate(&self, global: usize) -> (usize, usize) {
        let leaf = self.leaf_of[global];
        (leaf, global - self.starts[leaf])
    }
}

/// Build the layout for a leaf-interior list.
pub(crate) fn leaf_layout(leaves: &[ShapeInterior]) -> Option<LeafLayout> {
    let mut measures = Vec::new();
    let mut leaf_of = Vec::new();
    let mut inv = Vec::new();
    let mut starts = Vec::with_capacity(leaves.len());
    for (li, leaf) in leaves.iter().enumerate() {
        starts.push(measures.len());
        let inv_m = crate::xfl_morph::invert_matrix(&leaf.matrix.unwrap_or_default())?;
        for edge in &leaf.edges {
            measures.push(Measured::new(outline_pieces(edge)?));
            leaf_of.push(li);
            inv.push(inv_m);
        }
    }
    Some(LeafLayout {
        measures,
        leaf_of,
        inv,
        starts,
    })
}

pub(crate) fn lerp_segments(
    segs_a: &[EdgeSegment],
    segs_b: &[EdgeSegment],
    ms: &flex_xfl::Matrix2d,
    me: &flex_xfl::Matrix2d,
    inv_ms: &flex_xfl::Matrix2d,
    progress: f64,
) -> Vec<EdgeSegment> {
    segs_a
        .iter()
        .zip(segs_b)
        .map(|(a, b)| crate::xfl_morph::interpolate_segment_m(ms, me, inv_ms, a, b, progress))
        .collect()
}

/// Per-plan matrices for one leaf pair: (start, end, inverse-start).
pub(crate) fn plan_matrices(
    s_leaves: &[ShapeInterior],
    e_leaves: &[ShapeInterior],
    leaf: usize,
) -> Option<(flex_xfl::Matrix2d, flex_xfl::Matrix2d, flex_xfl::Matrix2d)> {
    let ms = s_leaves[leaf].matrix.unwrap_or_default();
    let me = e_leaves[leaf].matrix.unwrap_or_default();
    let inv_ms = crate::xfl_morph::invert_matrix(&ms)?;
    Some((ms, me, inv_ms))
}
