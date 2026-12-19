// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.SwitchedFillSidesFixerFloat`
//! edge-map machinery (Java inner `Edge` class +
//! coord-map helpers; the layer fix itself is in
//! `switched_fill_sides_fixer_float_fix`).
//!
//! Java `Edge` has identity equality (no
//! `equals` override); the port gives each edge
//! a unique `uid` and compares by it, matching
//! `indexOf`/`remove` identity semantics.
//! Coordinate-keyed `System.err` debug prints in
//! the Java fix loop are dropped (no behavior).

use std::collections::HashMap;

use super::switched_fill_sides_fixer_float_clean::clean_edge_map;
use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;

/// Id-graph edge (Java inner class `Edge`).
#[derive(Debug, Clone)]
pub struct SwitchedEdge {
    /// Unique identity (Java object identity).
    pub uid: usize,
    /// Start point id (Java `fromId`).
    pub from_id: i64,
    /// Control point id, `-1` for lines (Java
    /// `controlId`).
    pub control_id: i64,
    /// End point id (Java `toId`).
    pub to_id: i64,
    /// Fill style index (Java `fillStyleIdx`).
    pub fill_style_idx: i64,
}

impl PartialEq for SwitchedEdge {
    fn eq(&self, other: &Self) -> bool {
        self.uid == other.uid
    }
}

impl Eq for SwitchedEdge {}

impl std::hash::Hash for SwitchedEdge {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.uid.hash(state);
    }
}

/// Edge factory holding the uid counter (Java
/// object allocation identity).
#[derive(Debug, Default)]
pub struct EdgeFactory {
    next_uid: usize,
}

impl EdgeFactory {
    /// New curved edge (Java `(from,control,to,fill)`).
    pub fn curved(
        &mut self,
        from_id: i64,
        control_id: i64,
        to_id: i64,
        fill_style_idx: i64,
    ) -> SwitchedEdge {
        let uid = self.next_uid;
        self.next_uid += 1;
        SwitchedEdge {
            uid,
            from_id,
            control_id,
            to_id,
            fill_style_idx,
        }
    }

    /// New straight edge (Java `(from,to,fill)`).
    pub fn straight(&mut self, from_id: i64, to_id: i64, fill_style_idx: i64) -> SwitchedEdge {
        self.curved(from_id, -1, to_id, fill_style_idx)
    }

    /// Reversed edge with a new fill (Java
    /// `reverseWithNewFillStyle`).
    pub fn reverse_with_new_fill_style(
        &mut self,
        edge: &SwitchedEdge,
        new_fill_style_idx: i64,
    ) -> SwitchedEdge {
        self.curved(
            edge.to_id,
            edge.control_id,
            edge.from_id,
            new_fill_style_idx,
        )
    }

    /// Reversed edge (Java `reverse`).
    pub fn reverse(&mut self, edge: &SwitchedEdge) -> SwitchedEdge {
        self.reverse_with_new_fill_style(edge, edge.fill_style_idx)
    }

    /// Same direction, new fill (Java
    /// `sameWithNewFillStyle`).
    pub fn same_with_new_fill_style(
        &mut self,
        edge: &SwitchedEdge,
        new_fill_style_idx: i64,
    ) -> SwitchedEdge {
        self.curved(
            edge.from_id,
            edge.control_id,
            edge.to_id,
            new_fill_style_idx,
        )
    }
}

impl SwitchedEdge {
    /// Converts to a `BezierEdge` (Java
    /// `toBezierEdge`).
    #[must_use]
    pub fn to_bezier_edge(&self, id_to_point: &[Point2d]) -> BezierEdge {
        let from = id_to_point[usize::try_from(self.from_id).unwrap_or(0)];
        let to = id_to_point[usize::try_from(self.to_id).unwrap_or(0)];
        if self.control_id == -1 {
            BezierEdge::from_points(vec![from, to])
        } else {
            let control = id_to_point[usize::try_from(self.control_id).unwrap_or(0)];
            BezierEdge::from_points(vec![from, control, to])
        }
    }
}

/// Appends all of `v2` to `v1` (Java `appendEdges`).
pub fn append_edges(v1: &mut Vec<SwitchedEdge>, v2: &[SwitchedEdge]) {
    v1.extend(v2.iter().cloned());
}

/// Builds the per-fill edge map for shapes
/// `from..to` (Java `createEdgeMap` + `cleanEdgeMap`).
#[expect(
    clippy::implicit_hasher,
    reason = "callers pass the default SipHash map built in fixSidesInLayer"
)]
pub fn create_edge_map(
    factory: &mut EdgeFactory,
    shapes: &[Vec<BezierEdge>],
    fill_styles0: &[i64],
    fill_styles1: &[i64],
    from: usize,
    to: usize,
    point_to_id: &HashMap<Point2d, i64>,
) -> HashMap<i64, Vec<SwitchedEdge>> {
    let mut current_fill_edge_map: HashMap<i64, Vec<SwitchedEdge>> = HashMap::new();
    for i in from..to {
        let mut sub_path: Vec<SwitchedEdge> = Vec::new();
        for be in &shapes[i] {
            let from_id = *point_to_id.get(be.get_begin_point()).unwrap_or(&-1);
            let to_id = *point_to_id.get(be.get_end_point()).unwrap_or(&-1);
            if be.points.len() == 3 {
                let control_id = *point_to_id.get(&be.points[1]).unwrap_or(&-1);
                sub_path.push(factory.curved(from_id, control_id, to_id, fill_styles1[i]));
            } else {
                sub_path.push(factory.straight(from_id, to_id, fill_styles1[i]));
            }
        }
        process_sub_path(
            factory,
            &sub_path,
            fill_styles0[i],
            fill_styles1[i],
            &mut current_fill_edge_map,
        );
    }
    clean_edge_map(factory, &mut current_fill_edge_map);
    current_fill_edge_map
}

fn process_sub_path(
    factory: &mut EdgeFactory,
    sub_path: &[SwitchedEdge],
    fill_style_idx0: i64,
    fill_style_idx1: i64,
    current_fill_edge_map: &mut HashMap<i64, Vec<SwitchedEdge>>,
) {
    if fill_style_idx0 != 0 {
        let path = current_fill_edge_map.entry(fill_style_idx0).or_default();
        for edge in sub_path.iter().rev() {
            let rev = factory.reverse_with_new_fill_style(edge, fill_style_idx0);
            path.push(rev);
        }
    }
    if fill_style_idx1 != 0 {
        let path = current_fill_edge_map.entry(fill_style_idx1).or_default();
        append_edges(path, sub_path);
    }
}

/// Sorted-style concatenation (Java
/// `createPathFromEdgeMap`).
#[must_use]
#[expect(
    clippy::implicit_hasher,
    reason = "callers pass the default SipHash map built in fixSidesInLayer"
)]
pub fn create_path_from_edge_map(edge_map: &HashMap<i64, Vec<SwitchedEdge>>) -> Vec<SwitchedEdge> {
    let mut new_path: Vec<SwitchedEdge> = Vec::new();
    let mut style_idx_array: Vec<i64> = edge_map.keys().copied().collect();
    style_idx_array.sort_unstable();
    for style_idx in &style_idx_array {
        if let Some(edges) = edge_map.get(style_idx) {
            append_edges(&mut new_path, edges);
        }
    }
    new_path
}
