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
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    #[must_use]
    pub fn get_bounds(
        records: &[ShapeRecord],
        line_styles: &LineStyleArray,
        shape_num: i32,
        edge_bounds: bool,
    ) -> Rect {
        let mut x = 0;
        let mut y = 0;
        let mut max_x = 0;
        let mut max_y = 0;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut started = false;
        let mut line_width_half = 0;
        let mut current_styles: Option<&LineStyleArray> = Some(line_styles);
        for record in records {
            if !edge_bounds && let Self::StyleChange(style) = record {
                if style.state_new_styles
                    && let Some(new_styles) = &style.line_styles
                {
                    current_styles = Some(new_styles);
                }
                if style.state_line_style {
                    let line_width = if style.line_style == 0 {
                        0
                    } else {
                        let index = usize::try_from(style.line_style - 1).unwrap_or(usize::MAX);
                        match current_styles {
                            Some(LineStyleArray::V1(styles)) if shape_num <= 3 => {
                                styles.get(index).map_or(0, |entry| entry.width)
                            }
                            Some(LineStyleArray::V2(styles)) if shape_num > 3 => {
                                styles.get(index).map_or(0, |entry| entry.width)
                            }
                            _ => 0,
                        }
                    };
                    line_width_half = line_width / 2;
                }
            }
            if let Self::Curved(curved) = record {
                let x2 = x + curved.control_delta_x;
                let y2 = y + curved.control_delta_y;
                if x2 > max_x {
                    max_x = x2;
                }
                if y2 > max_y {
                    max_y = y2;
                }
                if !edge_bounds {
                    if x2 + line_width_half > max_x {
                        max_x = x2 + line_width_half;
                    }
                    if y2 + line_width_half > max_y {
                        max_y = y2 + line_width_half;
                    }
                }
                if started {
                    if y2 < min_y {
                        min_y = y2;
                    }
                    if x2 < min_x {
                        min_x = x2;
                    }
                    if !edge_bounds {
                        if y2 - line_width_half < min_y {
                            min_y = y2 - line_width_half;
                        }
                        if x2 - line_width_half < min_x {
                            min_x = x2 - line_width_half;
                        }
                    }
                }
            }
            x = record.change_x(x);
            y = record.change_y(y);
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
            if !edge_bounds {
                if x + line_width_half > max_x {
                    max_x = x + line_width_half;
                }
                if y + line_width_half > max_y {
                    max_y = y + line_width_half;
                }
            }
            if record.is_move() {
                started = true;
            }
            if started {
                if y < min_y {
                    min_y = y;
                }
                if x < min_x {
                    min_x = x;
                }
                if !edge_bounds {
                    if y - line_width_half < min_y {
                        min_y = y - line_width_half;
                    }
                    if x - line_width_half < min_x {
                        min_x = x - line_width_half;
                    }
                }
            }
        }
        if min_x == i32::MAX {
            min_x = 0;
        }
        if min_y == i32::MAX {
            min_y = 0;
        }
        Rect::new(min_x, max_x, min_y, max_y)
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
