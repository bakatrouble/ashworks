// SPDX-License-Identifier: LGPL-3.0-or-later
//! `rectCrossingsFor*` split from
//! `curve_crossings_path.rs` (Java `Curve`
//! rectangle-crossing statics).
use super::curve::{Curve, RECT_INTERSECTS};
use super::curve_rect_crossings_cubic::RectCrossingsForCubicInputs;
use crate::flash::math::point2d::{Point2d, Rect2d};
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// Read-only inputs of [`rect_crossings_for_quad`].
pub struct RectCrossingsForQuadInputs {
    pub crossings_in: i32,
    pub bounds: Rect2d,
    pub x0: f64,
    pub y0: f64,
    pub xc_in: f64,
    pub yc_in: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Arguments for [`rect_crossings_for_line`].
pub struct RectCrossingsForLineInputs {
    pub crossings_in: i32,
    pub bounds: Rect2d,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Mutable walk state of `rect_crossings_for_path`.
struct RectWalkState {
    crossings: i32,
    bounds: Rect2d,
    move_to: Point2d,
    current: Point2d,
}

impl RectWalkState {
    fn close_to_mov(&mut self) {
        if self.current != self.move_to {
            self.crossings = Curve::rect_crossings_for_line(&RectCrossingsForLineInputs {
                crossings_in: self.crossings,
                bounds: self.bounds,
                x0: self.current.x,
                y0: self.current.y,
                x1: self.move_to.x,
                y1: self.move_to.y,
            });
        }
    }

    fn advance_segment(&mut self, seg: &PathSegment) {
        match *seg {
            PathSegment::MoveTo(pt) => {
                self.close_to_mov();
                self.move_to = pt;
                self.current = pt;
            }
            PathSegment::LineTo(pt) => {
                self.crossings = Curve::rect_crossings_for_line(&RectCrossingsForLineInputs {
                    crossings_in: self.crossings,
                    bounds: self.bounds,
                    x0: self.current.x,
                    y0: self.current.y,
                    x1: pt.x,
                    y1: pt.y,
                });
                self.current = pt;
            }
            PathSegment::QuadTo(ctrl, end) => {
                self.crossings = Curve::rect_crossings_for_quad(
                    0,
                    &RectCrossingsForQuadInputs {
                        crossings_in: self.crossings,
                        bounds: self.bounds,
                        x0: self.current.x,
                        y0: self.current.y,
                        xc_in: ctrl.x,
                        yc_in: ctrl.y,
                        x1: end.x,
                        y1: end.y,
                    },
                );
                self.current = end;
            }
            PathSegment::CubicTo(c1, c2, end) => {
                self.crossings = Curve::rect_crossings_for_cubic(
                    end.x,
                    end.y,
                    0,
                    &RectCrossingsForCubicInputs {
                        crossings_in: self.crossings,
                        bounds: self.bounds,
                        x0: self.current.x,
                        y0: self.current.y,
                        xc0_in: c1.x,
                        yc0_in: c1.y,
                        xc1_in: c2.x,
                        yc1_in: c2.y,
                    },
                );
                self.current = end;
            }
            PathSegment::Close => {
                self.close_to_mov();
                self.current = self.move_to;
            }
        }
    }
}

impl Curve {
    /// Rect crossings for a path (Java
    /// `rectCrossingsForPath`).
    #[must_use]
    pub fn rect_crossings_for_path(segments: &[PathSegment], bounds: Rect2d) -> i32 {
        if bounds.max_x() <= bounds.min_x() || bounds.max_y() <= bounds.min_y() {
            return 0;
        }
        if segments.is_empty() {
            return 0;
        }
        let PathSegment::MoveTo(first) = segments[0] else {
            panic!("missing initial moveto in path definition");
        };
        Self::rect_crossings_walk(segments, bounds, first)
    }

    /// Walk phase of [`Self::rect_crossings_for_path`]:
    /// per-segment dispatch from the first MoveTo point.
    fn rect_crossings_walk(segments: &[PathSegment], bounds: Rect2d, first: Point2d) -> i32 {
        let mut state = RectWalkState {
            crossings: 0,
            bounds,
            move_to: first,
            current: first,
        };
        for seg in &segments[1..] {
            if state.crossings == RECT_INTERSECTS {
                break;
            }
            state.advance_segment(seg);
        }
        if state.crossings != RECT_INTERSECTS {
            state.close_to_mov();
        }
        state.crossings
    }

    /// Line rect crossings (Java
    /// `rectCrossingsForLine`).
    #[must_use]
    pub fn rect_crossings_for_line(args: &RectCrossingsForLineInputs) -> i32 {
        let RectCrossingsForLineInputs {
            crossings_in,
            bounds,
            x0,
            y0,
            x1,
            y1,
        } = *args;
        let crossings = crossings_in;
        if (y0 >= bounds.max_y() && y1 >= bounds.max_y())
            || (y0 <= bounds.min_y() && y1 <= bounds.min_y())
        {
            return crossings;
        }
        if x0 <= bounds.min_x() && x1 <= bounds.min_x() {
            return crossings;
        }
        if x0 >= bounds.max_x() && x1 >= bounds.max_x() {
            return Self::right_side_adjust(crossings, y0, y1, bounds);
        }
        if (x0 > bounds.min_x()
            && x0 < bounds.max_x()
            && y0 > bounds.min_y()
            && y0 < bounds.max_y())
            || (x1 > bounds.min_x()
                && x1 < bounds.max_x()
                && y1 > bounds.min_y()
                && y1 < bounds.max_y())
        {
            return RECT_INTERSECTS;
        }
        let xi0 = Self::adjusted_x(x0, y0, x1, y1, bounds);
        let xi1 = Self::adjusted_x(x1, y1, x0, y0, bounds);
        if xi0 <= bounds.min_x() && xi1 <= bounds.min_x() {
            return crossings;
        }
        if xi0 >= bounds.max_x() && xi1 >= bounds.max_x() {
            return Self::right_side_adjust(crossings, y0, y1, bounds);
        }
        RECT_INTERSECTS
    }

    /// Crossing adjustment for a segment right of the rect.
    fn right_side_adjust(mut crossings: i32, y0: f64, y1: f64, bounds: Rect2d) -> i32 {
        if y0 < y1 {
            if y0 <= bounds.min_y() {
                crossings += 1;
            }
            if y1 >= bounds.max_y() {
                crossings += 1;
            }
        } else if y1 < y0 {
            if y1 <= bounds.min_y() {
                crossings -= 1;
            }
            if y0 >= bounds.max_y() {
                crossings -= 1;
            }
        }
        crossings
    }

    /// X at a horizontal rect edge along the segment.
    fn adjusted_x(x: f64, y: f64, other_x: f64, other_y: f64, bounds: Rect2d) -> f64 {
        let mut xi = x;
        if y < bounds.min_y() {
            xi += (bounds.min_y() - y) * (other_x - x) / (other_y - y);
        } else if y > bounds.max_y() {
            xi += (bounds.max_y() - y) * (other_x - x) / (other_y - y);
        }
        xi
    }

    /// Quad rect crossings (Java
    /// `rectCrossingsForQuad`).
    #[must_use]
    pub fn rect_crossings_for_quad(level: i32, inputs: &RectCrossingsForQuadInputs) -> i32 {
        let crossings_in = inputs.crossings_in;
        let bounds = inputs.bounds;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let xc_in = inputs.xc_in;
        let yc_in = inputs.yc_in;
        let x1 = inputs.x1;
        let y1 = inputs.y1;

        let mut crossings = crossings_in;
        let (mut xc, mut yc) = (xc_in, yc_in);
        if (y0 >= bounds.max_y() && yc >= bounds.max_y() && y1 >= bounds.max_y())
            || (y0 <= bounds.min_y() && yc <= bounds.min_y() && y1 <= bounds.min_y())
        {
            return crossings;
        }
        if x0 <= bounds.min_x() && xc <= bounds.min_x() && x1 <= bounds.min_x() {
            return crossings;
        }
        if x0 >= bounds.max_x() && xc >= bounds.max_x() && x1 >= bounds.max_x() {
            if y0 < y1 {
                if y0 <= bounds.min_y() && y1 > bounds.min_y() {
                    crossings += 1;
                }
                if y0 < bounds.max_y() && y1 >= bounds.max_y() {
                    crossings += 1;
                }
            } else if y1 < y0 {
                if y1 <= bounds.min_y() && y0 > bounds.min_y() {
                    crossings -= 1;
                }
                if y1 < bounds.max_y() && y0 >= bounds.max_y() {
                    crossings -= 1;
                }
            }
            return crossings;
        }
        if (x0 < bounds.max_x()
            && x0 > bounds.min_x()
            && y0 < bounds.max_y()
            && y0 > bounds.min_y())
            || (x1 < bounds.max_x()
                && x1 > bounds.min_x()
                && y1 < bounds.max_y()
                && y1 > bounds.min_y())
        {
            return RECT_INTERSECTS;
        }
        if level > 52 {
            return Self::rect_crossings_for_line(&RectCrossingsForLineInputs {
                crossings_in: crossings,
                bounds,
                x0,
                y0,
                x1,
                y1,
            });
        }
        let x0c = f64::midpoint(x0, xc);
        let y0c = f64::midpoint(y0, yc);
        let xc1 = f64::midpoint(xc, x1);
        let yc1 = f64::midpoint(yc, y1);
        xc = f64::midpoint(x0c, xc1);
        yc = f64::midpoint(y0c, yc1);
        if xc.is_nan() || yc.is_nan() {
            return 0;
        }
        crossings = Self::rect_crossings_for_quad(
            level + 1,
            &RectCrossingsForQuadInputs {
                crossings_in: crossings,
                bounds,
                x0,
                y0,
                xc_in: x0c,
                yc_in: y0c,
                x1: xc,
                y1: yc,
            },
        );
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_quad(
                level + 1,
                &RectCrossingsForQuadInputs {
                    crossings_in: crossings,
                    bounds,
                    x0: xc,
                    y0: yc,
                    xc_in: xc1,
                    yc_in: yc1,
                    x1,
                    y1,
                },
            );
        }
        crossings
    }
}
