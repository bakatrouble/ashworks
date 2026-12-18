// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.xfl.ShapePaints`
//! (keeps independent SWF paints separate in
//! the planar XFL shape model).
//!
//! Deviations: the Java `SWF` parameter (used
//! only for `PathExporter` bitmap lookups
//! against a throwaway SWF in the morph
//! overload) is dropped — fill/line path
//! building adapts onto the shared
//! `build_shape_export_data` edge maps (the
//! Java `PathExporter.exportFillStyle`/
//! `exportLineStyle` statics). The morph
//! overload consumes the ported
//! `MorphShapeTag.getShapeAtRatio` through a
//! caller closure (the two morph tag structs
//! have no shared Rust base type).
//! Cubic segments reaching `records` are a typed
//! [`ShapePaintsError`] (FLEX-240; Java throws
//! `IllegalArgumentException`).

pub mod morph;

use std::collections::HashSet;

use crate::flash::exporters::shape::i_edge::IEdge;
use crate::flash::exporters::shape::shape_export_data::{ShapeInput, build_shape_export_data};
use crate::flash::math::area::{BezierArea, WindingRule};
use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::{Point2d, Rect2d, java_round_i32};
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::shape_layers::ShapeLayers;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// Even-odd winding rule value (Java
/// `ShapeTag.WIND_EVEN_ODD`).
pub const WIND_EVEN_ODD: i32 = 0;
/// Non-zero winding rule value (Java
/// `ShapeTag.WIND_NON_ZERO`).
pub const WIND_NON_ZERO: i32 = 1;

/// Shape-paints failure (FLEX-240; Java
/// `IllegalArgumentException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShapePaintsError {
    /// A cubic path segment reached the record builder.
    #[error("Unexpected SWF path segment CubicTo")]
    UnexpectedCubicSegment,
}

/// Shape paints helper (Java stateless class).
#[derive(Debug, Clone, Copy, Default)]
pub struct ShapePaints;

pub(crate) fn export_style_segments(
    shape_num: i32,
    shape: &ShapeWithStyle,
    style_index: i32,
    fill_style: bool,
) -> Vec<PathSegment> {
    let data = build_shape_export_data(shape_num, ShapeInput::WithStyle(shape));
    let paths = if fill_style {
        &data.fill_paths
    } else {
        &data.line_paths
    };
    let mut segments: Vec<PathSegment> = Vec::new();
    let (mut pos_x, mut pos_y) = (i32::MAX, i32::MAX);
    for path in paths {
        for edge in path {
            let edge_style = if fill_style {
                edge.fill_style_idx()
            } else {
                edge.line_style_idx()
            };
            if edge_style != style_index {
                continue;
            }
            if pos_x != edge.from_x() || pos_y != edge.from_y() {
                segments.push(PathSegment::MoveTo(Point2d::new(
                    f64::from(edge.from_x()),
                    f64::from(edge.from_y()),
                )));
            }
            match edge {
                IEdge::Curved {
                    control_x,
                    control_y,
                    ..
                } => segments.push(PathSegment::QuadTo(
                    Point2d::new(f64::from(*control_x), f64::from(*control_y)),
                    Point2d::new(f64::from(edge.to_x()), f64::from(edge.to_y())),
                )),
                IEdge::Straight { .. } => segments.push(PathSegment::LineTo(Point2d::new(
                    f64::from(edge.to_x()),
                    f64::from(edge.to_y()),
                ))),
            }
            pos_x = edge.to_x();
            pos_y = edge.to_y();
        }
        pos_x = i32::MAX;
        pos_y = i32::MAX;
    }
    segments
}

fn empty_paint(shape_num: i32) -> ShapeWithStyle {
    ShapeWithStyle {
        fill_styles: FillStyleArray::default(),
        line_styles: if shape_num <= 3 {
            LineStyleArray::V1(Vec::new())
        } else {
            LineStyleArray::V2(Vec::new())
        },
        ..ShapeWithStyle::default()
    }
}

fn close_record(records: &mut Vec<ShapeRecord>, x: i32, y: i32, start_x: i32, start_y: i32) {
    if x != start_x || y != start_y {
        records.push(ShapeRecord::Straight(StraightEdgeRecord {
            general_line_flag: true,
            delta_x: start_x - x,
            delta_y: start_y - y,
            ..StraightEdgeRecord::default()
        }));
    }
}

fn records_from_segments(
    segments: &[PathSegment],
    fill: bool,
) -> Result<Vec<ShapeRecord>, ShapePaintsError> {
    let mut result: Vec<ShapeRecord> = Vec::new();
    let (mut x, mut y) = (0_i32, 0_i32);
    let (mut start_x, mut start_y) = (0_i32, 0_i32);
    let mut has_path = false;
    for seg in segments {
        match *seg {
            PathSegment::MoveTo(pt) => {
                if fill && has_path {
                    close_record(&mut result, x, y, start_x, start_y);
                }
                x = java_round_i32(pt.x);
                y = java_round_i32(pt.y);
                let move_record = StyleChangeRecord {
                    state_move_to: true,
                    move_delta_x: x,
                    move_delta_y: y,
                    state_fill_style0: fill,
                    fill_style0: i32::from(fill),
                    state_line_style: !fill,
                    line_style: i32::from(!fill),
                    ..StyleChangeRecord::default()
                };
                start_x = x;
                start_y = y;
                has_path = true;
                result.push(ShapeRecord::StyleChange(move_record));
            }
            PathSegment::LineTo(pt) => {
                let delta_x = java_round_i32(pt.x) - x;
                let delta_y = java_round_i32(pt.y) - y;
                if delta_x != 0 || delta_y != 0 {
                    result.push(ShapeRecord::Straight(StraightEdgeRecord {
                        general_line_flag: true,
                        delta_x,
                        delta_y,
                        ..StraightEdgeRecord::default()
                    }));
                }
                x += delta_x;
                y += delta_y;
            }
            PathSegment::QuadTo(ctrl, end) => {
                let cx = java_round_i32(ctrl.x);
                let cy = java_round_i32(ctrl.y);
                let end_x = java_round_i32(end.x);
                let end_y = java_round_i32(end.y);
                let edge = CurvedEdgeRecord {
                    control_delta_x: cx - x,
                    control_delta_y: cy - y,
                    anchor_delta_x: end_x - cx,
                    anchor_delta_y: end_y - cy,
                    ..CurvedEdgeRecord::default()
                };
                x = end_x;
                y = end_y;
                if edge.control_delta_x != 0
                    || edge.control_delta_y != 0
                    || edge.anchor_delta_x != 0
                    || edge.anchor_delta_y != 0
                {
                    result.push(ShapeRecord::Curved(edge));
                }
            }
            PathSegment::CubicTo(_, _, _) => {
                return Err(ShapePaintsError::UnexpectedCubicSegment);
            }
            PathSegment::Close => {
                close_record(&mut result, x, y, start_x, start_y);
                x = start_x;
                y = start_y;
            }
        }
    }
    if fill && has_path {
        close_record(&mut result, x, y, start_x, start_y);
    }
    result.push(ShapeRecord::End(EndShapeRecord::default()));
    Ok(result)
}

fn rect_intersects(a: &Rect2d, b: &Rect2d) -> bool {
    a.width > 0.0
        && a.height > 0.0
        && b.width > 0.0
        && b.height > 0.0
        && a.min_x() < b.max_x()
        && b.min_x() < a.max_x()
        && a.min_y() < b.max_y()
        && b.min_y() < a.max_y()
}

impl ShapePaints {
    /// Style-bank layers with edges only (Java
    /// `splitLayers`).
    #[must_use]
    pub fn split_layers(source: &ShapeWithStyle, shape_num: i32) -> Vec<ShapeWithStyle> {
        ShapeLayers::split(source, shape_num)
            .into_iter()
            .filter(ShapeLayers::has_edges)
            .collect()
    }

    /// Coincident fill edges with differing
    /// fill0/fill1 pairs (Java
    /// `hasCoincidentFillEdges`).
    #[must_use]
    pub fn has_coincident_fill_edges(shape: &ShapeWithStyle) -> bool {
        let mut edges: HashSet<BezierEdge> = HashSet::new();
        let (mut x, mut y) = (0_i32, 0_i32);
        let (mut fill0, mut fill1) = (0_i32, 0_i32);
        for record in &shape.shape_records {
            let mut edge: Option<BezierEdge> = None;
            match record {
                ShapeRecord::StyleChange(change) => {
                    if change.state_new_styles {
                        edges.clear();
                    }
                    if change.state_fill_style0 {
                        fill0 = change.fill_style0;
                    }
                    if change.state_fill_style1 {
                        fill1 = change.fill_style1;
                    }
                }
                _ if fill0 != fill1 => match record {
                    ShapeRecord::Straight(_) => {
                        edge = Some(BezierEdge::line(
                            f64::from(x),
                            f64::from(y),
                            f64::from(record.change_x(x)),
                            f64::from(record.change_y(y)),
                        ));
                    }
                    ShapeRecord::Curved(curve) => {
                        let mut e = BezierEdge::quad(
                            f64::from(x),
                            f64::from(y),
                            f64::from(x + curve.control_delta_x),
                            f64::from(y + curve.control_delta_y),
                            f64::from(record.change_x(x)),
                            f64::from(record.change_y(y)),
                        );
                        e.shrink_to_line();
                        edge = Some(e);
                    }
                    _ => {}
                },
                _ => {}
            }
            x = record.change_x(x);
            y = record.change_y(y);
            if let Some(edge) = edge
                && !edge.is_empty()
            {
                if edges.contains(&edge) || edges.contains(&edge.reverse()) {
                    return true;
                }
                edges.insert(edge);
            }
        }
        false
    }

    /// Overlapping fills in one shape (Java
    /// `hasOverlappingFills(SWF, shapeNum,
    /// shape, winding)` without the SWF).
    #[must_use]
    pub fn has_overlapping_fills(
        shape_num: i32,
        shape: &ShapeWithStyle,
        winding: WindingRule,
    ) -> bool {
        if shape.fill_styles.fill_styles.len() < 2 {
            return false;
        }
        let mut areas: Vec<BezierArea> = Vec::new();
        for i in 0..shape.fill_styles.fill_styles.len() {
            let segments = export_style_segments(
                shape_num,
                shape,
                i32::try_from(i).unwrap_or(i32::MAX) + 1,
                true,
            );
            let area = BezierArea::from_path(&segments, winding);
            if area.is_empty() {
                continue;
            }
            for previous in &areas {
                if !rect_intersects(&previous.get_bounds2d(), &area.get_bounds2d()) {
                    continue;
                }
                let mut intersection = BezierArea::from_area(previous);
                intersection.intersect(&area);
                if !intersection.is_empty() {
                    return true;
                }
            }
            areas.push(area);
        }
        false
    }

    /// Paints with even-odd winding (Java
    /// `paints(swf, shapeNum, shape)`).
    ///
    /// # Errors
    /// [`ShapePaintsError`] on a cubic segment.
    pub fn paints_even_odd(
        shape_num: i32,
        shape: &ShapeWithStyle,
    ) -> Result<Vec<ShapeWithStyle>, ShapePaintsError> {
        Self::paints(shape_num, shape, WindingRule::EvenOdd)
    }

    /// Splits fills then strokes into
    /// independent single-style shapes (Java
    /// `paints`).
    ///
    /// # Errors
    /// [`ShapePaintsError`] on a cubic segment.
    pub fn paints(
        shape_num: i32,
        shape: &ShapeWithStyle,
        winding: WindingRule,
    ) -> Result<Vec<ShapeWithStyle>, ShapePaintsError> {
        let mut result: Vec<ShapeWithStyle> = Vec::new();
        for (i, fill_style) in shape.fill_styles.fill_styles.iter().enumerate() {
            let mut paint = empty_paint(shape_num);
            paint.fill_styles.fill_styles = vec![fill_style.clone()];
            let segments = export_style_segments(
                shape_num,
                shape,
                i32::try_from(i).unwrap_or(i32::MAX) + 1,
                true,
            );
            let area = BezierArea::from_path(&segments, winding);
            paint.shape_records = records_from_segments(&area.path_segments(), true)?;
            result.push(paint);
        }
        let line_count = match &shape.line_styles {
            LineStyleArray::V1(v) => v.len(),
            LineStyleArray::V2(v) => v.len(),
        };
        for i in 0..line_count {
            let mut paint = empty_paint(shape_num);
            paint.line_styles = match &shape.line_styles {
                LineStyleArray::V1(v) => LineStyleArray::V1(vec![v[i].clone()]),
                LineStyleArray::V2(v) => LineStyleArray::V2(vec![v[i].clone()]),
            };
            let segments = export_style_segments(
                shape_num,
                shape,
                i32::try_from(i).unwrap_or(i32::MAX) + 1,
                false,
            );
            paint.shape_records = records_from_segments(&segments, false)?;
            result.push(paint);
        }
        Ok(result)
    }
}
