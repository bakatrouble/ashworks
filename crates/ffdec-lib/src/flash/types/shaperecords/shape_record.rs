// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.shaperecords.SHAPERECORD`
//! (Java abstract class → enum; `getBounds` /
//! `straightToCurve` ported, rendering helpers
//! deferred, per-record point movement ported).
//!
//! Documented deviation: Java out-of-range line
//! style indexes throw; the port reads width 0.

use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::rect::Rect;

use super::curved_edge_record::CurvedEdgeRecord;
use super::end_shape_record::EndShapeRecord;
use super::straight_edge_record::StraightEdgeRecord;
use super::style_change_record::StyleChangeRecord;

/// Shape record (Java abstract `SHAPERECORD`).
#[derive(Debug, Clone)]
pub enum ShapeRecord {
    /// Style change (Java `StyleChangeRecord`).
    StyleChange(StyleChangeRecord),
    /// Straight edge (Java `StraightEdgeRecord`).
    Straight(StraightEdgeRecord),
    /// Curved edge (Java `CurvedEdgeRecord`).
    Curved(CurvedEdgeRecord),
    /// End marker (Java `EndShapeRecord`).
    End(EndShapeRecord),
}

/// Mutable walk state of [`ShapeRecord::get_bounds`].
struct BoundsAccum<'a> {
    x: i32,
    y: i32,
    max_x: i32,
    max_y: i32,
    min_x: i32,
    min_y: i32,
    started: bool,
    line_width_half: i32,
    current_styles: Option<&'a LineStyleArray>,
}

impl<'a> BoundsAccum<'a> {
    fn new(line_styles: &'a LineStyleArray) -> Self {
        Self {
            x: 0,
            y: 0,
            max_x: 0,
            max_y: 0,
            min_x: i32::MAX,
            min_y: i32::MAX,
            started: false,
            line_width_half: 0,
            current_styles: Some(line_styles),
        }
    }

    /// Style-change and curved-control phases of
    /// one record.
    fn process_record(&mut self, record: &'a ShapeRecord, shape_num: i32, edge_bounds: bool) {
        if !edge_bounds && let ShapeRecord::StyleChange(style) = record {
            if style.state_new_styles
                && let Some(new_styles) = &style.line_styles
            {
                self.current_styles = Some(new_styles);
            }
            if style.state_line_style {
                let line_width = if style.line_style == 0 {
                    0
                } else {
                    let index = usize::try_from(style.line_style - 1).unwrap_or(usize::MAX);
                    match self.current_styles {
                        Some(LineStyleArray::V1(styles)) if shape_num <= 3 => {
                            styles.get(index).map_or(0, |entry| entry.width)
                        }
                        Some(LineStyleArray::V2(styles)) if shape_num > 3 => {
                            styles.get(index).map_or(0, |entry| entry.width)
                        }
                        _ => 0,
                    }
                };
                self.line_width_half = line_width / 2;
            }
        }
        if let ShapeRecord::Curved(curved) = record {
            self.process_curved(curved, edge_bounds);
        }
        self.process_endpoint(record, edge_bounds);
    }

    /// Curved-control phase of one record: fold the
    /// control point into the bounds.
    fn process_curved(&mut self, curved: &CurvedEdgeRecord, edge_bounds: bool) {
        let x2 = self.x + curved.control_delta_x;
        let y2 = self.y + curved.control_delta_y;
        if x2 > self.max_x {
            self.max_x = x2;
        }
        if y2 > self.max_y {
            self.max_y = y2;
        }
        if !edge_bounds {
            if x2 + self.line_width_half > self.max_x {
                self.max_x = x2 + self.line_width_half;
            }
            if y2 + self.line_width_half > self.max_y {
                self.max_y = y2 + self.line_width_half;
            }
        }
        if self.started {
            self.fold_mins(x2, y2, edge_bounds);
        }
    }

    /// Folds one point into the min bounds
    /// (expanding by half the line width unless
    /// `edge_bounds`).
    fn fold_mins(&mut self, px: i32, py: i32, edge_bounds: bool) {
        if py < self.min_y {
            self.min_y = py;
        }
        if px < self.min_x {
            self.min_x = px;
        }
        if !edge_bounds {
            if py - self.line_width_half < self.min_y {
                self.min_y = py - self.line_width_half;
            }
            if px - self.line_width_half < self.min_x {
                self.min_x = px - self.line_width_half;
            }
        }
    }

    /// Endpoint phase of one record: advance the
    /// pen and fold it into the bounds.
    fn process_endpoint(&mut self, record: &ShapeRecord, edge_bounds: bool) {
        self.x = record.change_x(self.x);
        self.y = record.change_y(self.y);
        if self.x > self.max_x {
            self.max_x = self.x;
        }
        if self.y > self.max_y {
            self.max_y = self.y;
        }
        if !edge_bounds {
            if self.x + self.line_width_half > self.max_x {
                self.max_x = self.x + self.line_width_half;
            }
            if self.y + self.line_width_half > self.max_y {
                self.max_y = self.y + self.line_width_half;
            }
        }
        if record.is_move() {
            self.started = true;
        }
        if self.started {
            self.fold_mins(self.x, self.y, edge_bounds);
        }
    }

    fn finish(mut self) -> Rect {
        if self.min_x == i32::MAX {
            self.min_x = 0;
        }
        if self.min_y == i32::MAX {
            self.min_y = 0;
        }
        Rect::new(self.min_x, self.max_x, self.min_y, self.max_y)
    }
}

impl ShapeRecord {
    /// Converts a straight edge to a curved edge
    /// through its midpoint (Java static
    /// `straightToCurve`, SHAPERECORD.java:199-207).
    #[must_use]
    pub fn straight_to_curve(ser: &StraightEdgeRecord) -> CurvedEdgeRecord {
        let mut ret = CurvedEdgeRecord::default();
        ret.control_delta_x = ser.delta_x / 2;
        ret.control_delta_y = ser.delta_y / 2;
        ret.anchor_delta_x = ser.delta_x - ret.control_delta_x;
        ret.anchor_delta_y = ser.delta_y - ret.control_delta_y;
        ret.calculate_bits();
        ret
    }

    /// End-of-shape marker (Java
    /// `instanceof EndShapeRecord`).
    #[must_use]
    pub const fn is_end(&self) -> bool {
        matches!(self, Self::End(_))
    }

    /// Whether the record is a move (Java
    /// `isMove`).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        match self {
            Self::StyleChange(r) => r.is_move(),
            Self::Straight(r) => r.is_move(),
            Self::Curved(r) => r.is_move(),
            Self::End(r) => r.is_move(),
        }
    }

    /// X after this record (Java `changeX`).
    #[must_use]
    pub fn change_x(&self, x: i32) -> i32 {
        match self {
            Self::StyleChange(r) => r.change_x(x),
            Self::Straight(r) => r.change_x(x),
            Self::Curved(r) => r.change_x(x),
            Self::End(r) => r.change_x(x),
        }
    }

    /// Y after this record (Java `changeY`).
    #[must_use]
    pub fn change_y(&self, y: i32) -> i32 {
        match self {
            Self::StyleChange(r) => r.change_y(y),
            Self::Straight(r) => r.change_y(y),
            Self::Curved(r) => r.change_y(y),
            Self::End(r) => r.change_y(y),
        }
    }

    /// Shape bounds (Java static `getBounds`):
    /// walks the records tracking the pen position,
    /// expanding the box by half the current line
    /// width unless `edge_bounds`.
    #[must_use]
    pub fn get_bounds<'a>(
        records: &'a [ShapeRecord],
        line_styles: &'a LineStyleArray,
        shape_num: i32,
        edge_bounds: bool,
    ) -> Rect {
        let mut bounds = BoundsAccum::new(line_styles);
        for record in records {
            bounds.process_record(record, shape_num, edge_bounds);
        }
        bounds.finish()
    }

    /// Maximum line width over the records'
    /// style changes (Java `getMaxStrokeWidth`,
    /// SHAPERECORD.java:548-575; `base_line_styles`
    /// is Java's nullable base array, new-styles
    /// records replace it as the walk proceeds —
    /// a missing styles array reads width 0 where
    /// Java would dereference null).
    #[must_use]
    pub fn get_max_stroke_width(
        records: &[ShapeRecord],
        base_line_styles: Option<&LineStyleArray>,
        shape_num: i32,
    ) -> i32 {
        let mut current: Option<&LineStyleArray> = base_line_styles;
        let mut ret = 0;
        for record in records {
            if let Self::StyleChange(style) = record {
                if style.state_new_styles
                    && let Some(new_styles) = &style.line_styles
                {
                    current = Some(new_styles);
                }
                if style.state_line_style && style.line_style > 0 {
                    let index = usize::try_from(style.line_style - 1).unwrap_or(usize::MAX);
                    let width = match current {
                        Some(LineStyleArray::V1(styles)) if shape_num <= 3 => {
                            styles.get(index).map_or(0, |entry| entry.width)
                        }
                        Some(LineStyleArray::V2(styles)) if shape_num > 3 => {
                            styles.get(index).map_or(0, |entry| entry.width)
                        }
                        _ => 0,
                    };
                    if width > ret {
                        ret = width;
                    }
                }
            }
        }
        ret
    }
}
