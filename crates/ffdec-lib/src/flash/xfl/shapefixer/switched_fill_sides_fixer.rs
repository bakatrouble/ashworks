// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.SwitchedFillSidesFixer`
//! polygon/grid machinery (Java inner `Polygon`
//! + `GridIndex` + `buildContainment`).
//!
//! The layer fix lives in
//! `switched_fill_sides_fixer_fix`.
//!
//! Java object graphs port as indices into a
//! `Vec<Polygon>` (children/parent/query
//! results are polygon indices). `GeneralPath`
//! ports as `PathSegment` lists.

use std::collections::{HashMap, HashSet};

use crate::flash::exporters::shape::i_edge::IEdge;
use crate::flash::math::area::{BezierArea, WindingRule};
use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::{Point2d, Rect2d};
use crate::flash::xfl::shapefixer::path_area::PathSegment;
use crate::flash::xfl::shapefixer::path_area::{Orientation, orientation_single_closed};

/// Shoelace area of an edge loop (Java static
/// `polygonArea`).
#[must_use]
pub fn polygon_area(loop_edges: &[IEdge]) -> f64 {
    let mut area = 0.0;
    for e in loop_edges {
        if let IEdge::Curved {
            control_x,
            control_y,
            ..
        } = e
        {
            area += f64::from(e.from_x()) * f64::from(*control_y)
                - f64::from(*control_x) * f64::from(e.from_y());
            area += f64::from(*control_x) * f64::from(e.to_y())
                - f64::from(e.to_x()) * f64::from(*control_y);
            continue;
        }
        area += f64::from(e.from_x()) * f64::from(e.to_y())
            - f64::from(e.to_x()) * f64::from(e.from_y());
    }
    area / 2.0
}

/// Converts an `IEdge` to a `BezierEdge` (Java
/// `iEdgeToBezier`).
#[must_use]
pub fn iedge_to_bezier(ie: &IEdge) -> BezierEdge {
    match ie {
        IEdge::Curved {
            control_x,
            control_y,
            ..
        } => BezierEdge::quad(
            f64::from(ie.from_x()),
            f64::from(ie.from_y()),
            f64::from(*control_x),
            f64::from(*control_y),
            f64::from(ie.to_x()),
            f64::from(ie.to_y()),
        ),
        IEdge::Straight { .. } => BezierEdge::line(
            f64::from(ie.from_x()),
            f64::from(ie.from_y()),
            f64::from(ie.to_x()),
            f64::from(ie.to_y()),
        ),
    }
}

/// One closed edge loop with its resolved area
/// (Java inner class `Polygon`).
#[derive(Debug)]
pub struct Polygon {
    /// Loop edges (Java `list`).
    pub list: Vec<IEdge>,
    /// Contained child polygon indices (Java
    /// `children`).
    pub children: Vec<usize>,
    /// Counter-clockwise winding (Java `ccw`).
    pub ccw: bool,
    /// Global fill style index (Java
    /// `fillStyle`).
    pub fill_style: i32,
    /// Even containment depth (Java `filled`).
    pub filled: bool,
    /// Parent polygon index (Java `parent`).
    pub parent: Option<usize>,
    /// Resolved enclosed area (Java `areaObj`).
    pub area_obj: BezierArea,
    /// Absolute PathArea area (Java `area`).
    pub area: f64,
    /// Bounds (Java `bbox`).
    pub bbox: Rect2d,
}

impl Polygon {
    /// New polygon (Java `Polygon` constructor:
    /// path, orientation, area object, bounds).
    #[must_use]
    pub fn new(list: Vec<IEdge>, fill_style: i32) -> Self {
        let segments = Self::to_path_segments(&list);
        let (orientation, area) = orientation_single_closed(&segments);
        let area_obj = BezierArea::from_path(&segments, WindingRule::NonZero);
        let bbox = area_obj.get_bounds2d();
        Self {
            list,
            children: Vec::new(),
            ccw: orientation == Orientation::CounterClockwise,
            fill_style,
            filled: true,
            parent: None,
            area_obj,
            area,
            bbox,
        }
    }

    fn to_path_segments(list: &[IEdge]) -> Vec<PathSegment> {
        use crate::flash::xfl::shapefixer::path_area::PathSegment;
        let mut segments: Vec<PathSegment> = Vec::new();
        let (mut last_x, mut last_y) = (i32::MAX, i32::MAX);
        for e in list {
            if last_x == i32::MAX || last_x != e.from_x() || last_y != e.from_y() {
                segments.push(PathSegment::MoveTo(Point2d::new(
                    f64::from(e.from_x()),
                    f64::from(e.from_y()),
                )));
            }
            match e {
                IEdge::Curved {
                    control_x,
                    control_y,
                    ..
                } => segments.push(PathSegment::QuadTo(
                    Point2d::new(f64::from(*control_x), f64::from(*control_y)),
                    Point2d::new(f64::from(e.to_x()), f64::from(e.to_y())),
                )),
                IEdge::Straight { .. } => segments.push(PathSegment::LineTo(Point2d::new(
                    f64::from(e.to_x()),
                    f64::from(e.to_y()),
                ))),
            }
            last_x = e.to_x();
            last_y = e.to_y();
        }
        if list
            .first()
            .is_some_and(|first| last_x == first.from_x() && last_y == first.from_y())
        {
            segments.push(PathSegment::Close);
        }
        segments
    }

    /// Whether this polygon fully contains
    /// `other` (Java `contains`: area
    /// difference is empty).
    #[must_use]
    pub fn contains(&self, other: &Polygon) -> bool {
        if other.area_obj.is_empty() {
            return false;
        }
        let mut diff = BezierArea::from_area(&other.area_obj);
        diff.subtract(&self.area_obj);
        diff.is_empty()
    }

    /// Debug rendering (Java `toString`).
    #[must_use]
    pub fn to_debug_string(&self) -> String {
        use std::fmt::Write as _;
        let mut sb = String::new();
        for e in &self.list {
            let _ = write!(sb, "M {} {} ", e.from_x(), e.from_y());
            match e {
                IEdge::Curved {
                    control_x,
                    control_y,
                    ..
                } => {
                    let _ = write!(sb, "Q {control_x} {control_y} ");
                }
                IEdge::Straight { .. } => sb.push_str("L "),
            }
            let _ = write!(sb, "{} {} ", e.to_x(), e.to_y());
        }
        sb.trim().to_string()
    }
}

impl std::fmt::Display for Polygon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_debug_string())
    }
}

/// Uniform grid over polygon bounds (Java
/// inner class `GridIndex`; query results are
/// polygon indices into the caller's slice).
#[derive(Debug)]
pub(super) struct GridIndex {
    cell_size: f64,
    cells: HashMap<i64, Vec<usize>>,
    min_x: f64,
    min_y: f64,
}

impl GridIndex {
    /// Builds the index (Java `GridIndex`
    /// constructor).
    pub(super) fn new(polys: &[Polygon], indices: &[usize], cell_size: f64) -> Self {
        let (mut west, mut north) = (f64::INFINITY, f64::INFINITY);
        for &i in indices {
            let b = polys[i].bbox;
            if b.min_x() < west {
                west = b.min_x();
            }
            if b.min_y() < north {
                north = b.min_y();
            }
        }
        let mut cells: HashMap<i64, Vec<usize>> = HashMap::new();
        let mut index = Self {
            cell_size,
            cells: HashMap::new(),
            min_x: west,
            min_y: north,
        };
        for &i in indices {
            let bbox = polys[i].bbox;
            index.for_each_cell(&bbox, &mut |gx, gy| {
                cells.entry(Self::key(gx, gy)).or_default().push(i);
            });
        }
        index.cells = cells;
        index
    }

    fn key(gx: i32, gy: i32) -> i64 {
        (i64::from(gx) << 32) ^ i64::from(gy.cast_unsigned())
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the floored cell coordinate"
    )]
    fn gx(&self, x: f64) -> i32 {
        ((x - self.min_x) / self.cell_size).floor() as i32
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the floored cell coordinate"
    )]
    fn gy(&self, y: f64) -> i32 {
        ((y - self.min_y) / self.cell_size).floor() as i32
    }

    fn for_each_cell(&self, r: &Rect2d, cc: &mut dyn FnMut(i32, i32)) {
        let x0 = self.gx(r.min_x());
        let x1 = self.gx(r.max_x());
        let y0 = self.gy(r.min_y());
        let y1 = self.gy(r.max_y());
        for x in x0..=x1 {
            for y in y0..=y1 {
                cc(x, y);
            }
        }
    }

    /// Overlapping-cell candidates, deduplicated
    /// in first-seen order (Java `query`).
    pub(super) fn query(&self, r: &Rect2d) -> Vec<usize> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut result: Vec<usize> = Vec::new();
        self.for_each_cell(r, &mut |gx, gy| {
            if let Some(bucket) = self.cells.get(&Self::key(gx, gy)) {
                for &i in bucket {
                    if seen.insert(i) {
                        result.push(i);
                    }
                }
            }
        });
        result
    }
}

fn rect_contains(outer: &Rect2d, inner: &Rect2d) -> bool {
    inner.min_x() >= outer.min_x()
        && inner.max_x() <= outer.max_x()
        && inner.min_y() >= outer.min_y()
        && inner.max_y() <= outer.max_y()
}

/// Assigns containment parents per fill style
/// (Java static `buildContainment`).
pub(super) fn build_containment(polygons: &mut [Polygon]) {
    let mut by_style: HashMap<i32, Vec<usize>> = HashMap::new();
    for (i, poly) in polygons.iter().enumerate() {
        by_style.entry(poly.fill_style).or_default().push(i);
    }
    for group in by_style.values_mut() {
        let avg_w = average(
            &group
                .iter()
                .map(|&i| polygons[i].bbox.width())
                .collect::<Vec<_>>(),
        );
        let avg_h = average(
            &group
                .iter()
                .map(|&i| polygons[i].bbox.height())
                .collect::<Vec<_>>(),
        );
        let cell_size = avg_w.max(avg_h).max(1.0);
        let index = GridIndex::new(polygons, group, cell_size);
        group.sort_by(|&a, &b| polygons[b].area.total_cmp(&polygons[a].area));
        for pos in (0..group.len()).rev() {
            let inner_idx = group[pos];
            let candidates = index.query(&polygons[inner_idx].bbox);
            let mut best_parent: Option<usize> = None;
            let mut best_area = f64::INFINITY;
            for outer_idx in candidates {
                if outer_idx == inner_idx {
                    continue;
                }
                if polygons[outer_idx].area <= polygons[inner_idx].area {
                    continue;
                }
                if !rect_contains(&polygons[outer_idx].bbox, &polygons[inner_idx].bbox) {
                    continue;
                }
                if polygons[outer_idx].contains(&polygons[inner_idx])
                    && polygons[outer_idx].area < best_area
                {
                    best_area = polygons[outer_idx].area;
                    best_parent = Some(outer_idx);
                }
            }
            if let Some(parent_idx) = best_parent {
                polygons[parent_idx].children.push(inner_idx);
            }
        }
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "group size fits f64 exactly here"
)]
fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        1.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}
