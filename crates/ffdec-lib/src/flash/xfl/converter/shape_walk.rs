// SPDX-License-Identifier: LGPL-3.0-or-later
//! Walk state of `shape::convert_shape_planes`
//! (split for the layout limit).

use ash_xfl::{EdgeSegment, RawAttrs, ShapeEdge, ShapeInterior};

use crate::flash::types::matrix::Matrix;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

use super::context::Converter;
use super::shape::{ShapePlane, transform_point};
use super::shape_styles::{fill_entries, stroke_entries};

/// Walk flag: morph-shape segmentation.
pub(super) const WALK_MORPHSHAPE: u8 = 1;
/// Walk flag: small (icon) shape scaling.
pub(super) const WALK_SMALL: u8 = 1 << 1;
/// Walk flag: current interior has an edge.
const WALK_HAS_EDGE: u8 = 1 << 2;
/// Walk flag: current group has a move.
const WALK_GROUP_HAS_MOVE: u8 = 1 << 3;

/// Mutable walk state of
/// `shape::convert_shape_planes`.
pub(super) struct ShapePlaneWalk<'a, 'b> {
    pub(super) converter: &'b mut Converter<'a>,
    pub(super) mat: &'b Matrix,
    pub(super) shape_num: i32,
    pub(super) flags: u8,
    pub(super) scale: f64,
    pub(super) planes: Vec<ShapePlane>,
    pub(super) current: ShapeInterior,
    pub(super) pending: Vec<EdgeSegment>,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) group_start: (f64, f64),
    pub(super) last_move: (f64, f64),
    pub(super) primary_fill: i32,
    pub(super) secondary_fill: i32,
    pub(super) stroke: i32,
}

impl ShapePlaneWalk<'_, '_> {
    fn morphshape(&self) -> bool {
        self.flags & WALK_MORPHSHAPE != 0
    }

    fn small(&self) -> bool {
        self.flags & WALK_SMALL != 0
    }

    fn has_edge(&self) -> bool {
        self.flags & WALK_HAS_EDGE != 0
    }

    fn set_has_edge(&mut self, on: bool) {
        if on {
            self.flags |= WALK_HAS_EDGE;
        } else {
            self.flags &= !WALK_HAS_EDGE;
        }
    }

    fn group_has_move(&self) -> bool {
        self.flags & WALK_GROUP_HAS_MOVE != 0
    }

    fn set_group_has_move(&mut self, on: bool) {
        if on {
            self.flags |= WALK_GROUP_HAS_MOVE;
        } else {
            self.flags &= !WALK_GROUP_HAS_MOVE;
        }
    }

    /// Flushes pending edges into the current interior.
    pub(super) fn flush(&mut self, needs_move: bool, close: bool, close_point: (f64, f64)) {
        let first_style = self.primary_fill;
        let second_style = self.secondary_fill;
        let stroke_idx = self.stroke;
        let prefix = (
            self.group_start.0 * self.scale,
            self.group_start.1 * self.scale,
        );
        if self.pending.is_empty() || !(first_style > 0 || second_style > 0 || stroke_idx > 0) {
            self.pending.clear();
            return;
        }
        let mut segments: Vec<EdgeSegment> = Vec::new();
        if needs_move {
            segments.push(EdgeSegment::MoveTo(prefix.0, prefix.1));
        }
        // Stroke-only duplicate suppression
        // (XFLConverter.java:469-479 #2031).
        let stroke_only = first_style == 0 && second_style == 0 && stroke_idx != 0;
        for segment in self.pending.drain(..) {
            if stroke_only && segments.contains(&segment) {
                continue;
            }
            segments.push(segment);
        }
        if close {
            segments.push(EdgeSegment::LineTo(close_point.0, close_point.1));
        }
        self.current.edges.push(ShapeEdge {
            fill_style_0: u16::try_from(first_style.max(0)).unwrap_or(u16::MAX),
            fill_style_1: u16::try_from(second_style.max(0)).unwrap_or(u16::MAX),
            stroke_style: u16::try_from(stroke_idx.max(0)).unwrap_or(u16::MAX),
            segments,
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: RawAttrs::new(),
        });
        self.set_has_edge(true);
    }

    /// Close condition/point shared by the flush sites.
    #[expect(clippy::float_cmp, reason = "convertShapeLayer segmentation loop")]
    fn close_point(&self) -> (bool, (f64, f64)) {
        let close = self.morphshape()
            && (self.primary_fill > 0 || self.secondary_fill > 0)
            && (self.last_move.0 != self.x || self.last_move.1 != self.y);
        let close_point = transform_point(
            self.mat,
            self.last_move.0 * self.scale,
            self.last_move.1 * self.scale,
        );
        (close, close_point)
    }

    pub(super) fn process_style_change(&mut self, scr: &StyleChangeRecord) {
        if scr.state_new_styles {
            let (close, close_point) = self.close_point();
            let needs_move = !self.pending.is_empty() && !self.group_has_move();
            self.flush(needs_move, close, close_point);
            self.set_group_has_move(false);
            if self.has_edge() || !self.current.edges.is_empty() {
                self.planes.push(ShapePlane {
                    interior: std::mem::take(&mut self.current),
                });
            }
            self.set_has_edge(false);
            let new_fills = scr
                .fill_styles
                .as_ref()
                .map_or_else(Vec::new, |f| f.fill_styles.clone());
            let new_strokes = scr.line_styles.clone();
            self.current = ShapeInterior {
                matrix: None,
                fills: fill_entries(self.converter, self.mat, &new_fills, self.shape_num),
                strokes: new_strokes.as_ref().map_or_else(Vec::new, |s| {
                    stroke_entries(self.converter, self.mat, s, self.shape_num, self.small())
                }),
                edges: Vec::new(),
            };
            self.primary_fill = -1;
            self.secondary_fill = -1;
            self.stroke = -1;
            self.group_start = (self.x, self.y);
        }
        if !self.pending.is_empty() {
            let (close, close_point) = self.close_point();
            let needs_move = !self.group_has_move();
            self.flush(needs_move, close, close_point);
            self.set_group_has_move(false);
            self.group_start = (self.x, self.y);
        }
        if scr.state_fill_style0 {
            self.primary_fill = scr.fill_style0;
        }
        if scr.state_fill_style1 {
            self.secondary_fill = scr.fill_style1;
        }
        if scr.state_line_style {
            self.stroke = scr.line_style;
        }
        if scr.state_move_to {
            self.x = f64::from(scr.move_delta_x);
            self.y = f64::from(scr.move_delta_y);
            self.last_move = (self.x, self.y);
            let (tx, ty) = transform_point(self.mat, self.x * self.scale, self.y * self.scale);
            self.set_group_has_move(true);
            self.pending.push(EdgeSegment::MoveTo(tx, ty));
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "convertShapeLayer segmentation loop"
    )]
    pub(super) fn process_straight(&mut self, sr: &StraightEdgeRecord) {
        let nx = f64::from(sr.change_x(self.x.round() as i32));
        let ny = f64::from(sr.change_y(self.y.round() as i32));
        let (tx, ty) = transform_point(self.mat, nx * self.scale, ny * self.scale);
        self.pending.push(EdgeSegment::LineTo(tx, ty));
        self.x = nx;
        self.y = ny;
    }

    pub(super) fn process_curved(&mut self, cr: &CurvedEdgeRecord) {
        let control = (
            self.x + f64::from(cr.control_delta_x),
            self.y + f64::from(cr.control_delta_y),
        );
        let anchor = (
            control.0 + f64::from(cr.anchor_delta_x),
            control.1 + f64::from(cr.anchor_delta_y),
        );
        let (tcx, tcy) = transform_point(self.mat, control.0 * self.scale, control.1 * self.scale);
        let (tax, tay) = transform_point(self.mat, anchor.0 * self.scale, anchor.1 * self.scale);
        self.pending.push(EdgeSegment::CurveTo(tcx, tcy, tax, tay));
        self.x = anchor.0;
        self.y = anchor.1;
    }

    pub(super) fn finish(mut self) -> Vec<ShapePlane> {
        let (close, close_point) = self.close_point();
        let needs_move = !self.pending.is_empty() && !self.group_has_move();
        self.flush(needs_move, close, close_point);
        if self.has_edge() || !self.current.edges.is_empty() {
            self.planes.push(ShapePlane {
                interior: self.current,
            });
        }
        self.planes
    }
}
