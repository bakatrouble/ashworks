// SPDX-License-Identifier: LGPL-3.0-or-later
//! `pointCrossingsForPath`/`rectCrossingsForPath`
//! statics split from `curve.rs` (Java `Curve`
//! static helpers; Java `PathIterator` ports as
//! `PathSegment` slices, and the missing-
//! initial-moveto `IllegalPathStateException`
//! ports as a panic).
#![expect(
    clippy::float_cmp,
    reason = "path crossing tests compare copied endpoint coordinates for exact identity along the path"
)]

use super::curve::Curve;
use crate::flash::math::point2d::Point2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// Arguments for [`point_crossings_for_cubic`].
pub struct PointCrossingsForCubicArgs {
    pub px: f64,
    pub py: f64,
    pub x0: f64,
    pub y0: f64,
    pub xc0_in: f64,
    pub yc0_in: f64,
    pub xc1_in: f64,
    pub yc1_in: f64,
    pub x1: f64,
    pub y1: f64,
    pub level: i32,
}

/// Arguments for [`point_crossings_for_quad`].
pub struct PointCrossingsForQuadArgs {
    pub px: f64,
    pub py: f64,
    pub x0: f64,
    pub y0: f64,
    pub xc_in: f64,
    pub yc_in: f64,
    pub x1: f64,
    pub y1: f64,
    pub level: i32,
}

impl Curve {
    /// Point crossings for a path (Java
    /// `pointCrossingsForPath`).
    #[must_use]
    pub fn point_crossings_for_path(segments: &[PathSegment], px: f64, py: f64) -> i32 {
        if segments.is_empty() {
            return 0;
        }
        let PathSegment::MoveTo(first) = segments[0] else {
            panic!("missing initial moveto in path definition");
        };
        let mut move_to = first;
        let mut current = first;
        let probe = Point2d::new(px, py);
        let mut crossings = 0_i32;
        for seg in &segments[1..] {
            match *seg {
                PathSegment::MoveTo(pt) => {
                    if current.y != move_to.y {
                        crossings += Self::point_crossings_for_line(probe, current, move_to);
                    }
                    move_to = pt;
                    current = pt;
                }
                PathSegment::LineTo(pt) => {
                    crossings += Self::point_crossings_for_line(probe, current, pt);
                    current = pt;
                }
                PathSegment::QuadTo(ctrl, end) => {
                    crossings += Self::point_crossings_for_quad(&PointCrossingsForQuadArgs {
                        px,
                        py,
                        x0: current.x,
                        y0: current.y,
                        xc_in: ctrl.x,
                        yc_in: ctrl.y,
                        x1: end.x,
                        y1: end.y,
                        level: 0,
                    });
                    current = end;
                }
                PathSegment::CubicTo(c1, c2, end) => {
                    crossings += Self::point_crossings_for_cubic(&PointCrossingsForCubicArgs {
                        px,
                        py,
                        x0: current.x,
                        y0: current.y,
                        xc0_in: c1.x,
                        yc0_in: c1.y,
                        xc1_in: c2.x,
                        yc1_in: c2.y,
                        x1: end.x,
                        y1: end.y,
                        level: 0,
                    });
                    current = end;
                }
                PathSegment::Close => {
                    if current.y != move_to.y {
                        crossings += Self::point_crossings_for_line(probe, current, move_to);
                    }
                    current = move_to;
                }
            }
        }
        if current.y != move_to.y {
            crossings += Self::point_crossings_for_line(probe, current, move_to);
        }
        crossings
    }

    /// Line point crossings (Java
    /// `pointCrossingsForLine`).
    #[must_use]
    pub fn point_crossings_for_line(probe: Point2d, from: Point2d, to: Point2d) -> i32 {
        if probe.y < from.y && probe.y < to.y {
            return 0;
        }
        if probe.y >= from.y && probe.y >= to.y {
            return 0;
        }
        if probe.x >= from.x && probe.x >= to.x {
            return 0;
        }
        if probe.x < from.x && probe.x < to.x {
            return if from.y < to.y { 1 } else { -1 };
        }
        let xintercept = from.x + (probe.y - from.y) * (to.x - from.x) / (to.y - from.y);
        if probe.x >= xintercept {
            return 0;
        }
        if from.y < to.y { 1 } else { -1 }
    }

    /// Quad point crossings (Java
    /// `pointCrossingsForQuad`).
    #[must_use]
    pub fn point_crossings_for_quad(args: &PointCrossingsForQuadArgs) -> i32 {
        let PointCrossingsForQuadArgs {
            px,
            py,
            x0,
            y0,
            xc_in,
            yc_in,
            x1,
            y1,
            level,
        } = *args;
        let (mut xc, mut yc) = (xc_in, yc_in);
        if (py < y0 && py < yc && py < y1) || (py >= y0 && py >= yc && py >= y1) {
            return 0;
        }
        if px >= x0 && px >= xc && px >= x1 {
            return 0;
        }
        if px < x0 && px < xc && px < x1 {
            if py >= y0 {
                if py < y1 {
                    return 1;
                }
            } else if py >= y1 {
                return -1;
            }
            return 0;
        }
        if level > 52 {
            return Self::point_crossings_for_line(
                Point2d::new(px, py),
                Point2d::new(x0, y0),
                Point2d::new(x1, y1),
            );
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
        Self::point_crossings_for_quad(&PointCrossingsForQuadArgs {
            px,
            py,
            x0,
            y0,
            xc_in: x0c,
            yc_in: y0c,
            x1: xc,
            y1: yc,
            level: level + 1,
        }) + Self::point_crossings_for_quad(&PointCrossingsForQuadArgs {
            px,
            py,
            x0: xc,
            y0: yc,
            xc_in: xc1,
            yc_in: yc1,
            x1,
            y1,
            level: level + 1,
        })
    }

    /// Cubic point crossings (Java
    /// `pointCrossingsForCubic`).
    #[must_use]
    pub fn point_crossings_for_cubic(args: &PointCrossingsForCubicArgs) -> i32 {
        let PointCrossingsForCubicArgs {
            px,
            py,
            x0,
            y0,
            xc0_in,
            yc0_in,
            xc1_in,
            yc1_in,
            x1,
            y1,
            level,
        } = *args;
        let (mut xc0, mut yc0, mut xc1, mut yc1) = (xc0_in, yc0_in, xc1_in, yc1_in);
        if (py < y0 && py < yc0 && py < yc1 && py < y1)
            || (py >= y0 && py >= yc0 && py >= yc1 && py >= y1)
        {
            return 0;
        }
        if px >= x0 && px >= xc0 && px >= xc1 && px >= x1 {
            return 0;
        }
        if px < x0 && px < xc0 && px < xc1 && px < x1 {
            if py >= y0 {
                if py < y1 {
                    return 1;
                }
            } else if py >= y1 {
                return -1;
            }
            return 0;
        }
        if level > 52 {
            return Self::point_crossings_for_line(
                Point2d::new(px, py),
                Point2d::new(x0, y0),
                Point2d::new(x1, y1),
            );
        }
        let mut mid = Point2d::new(f64::midpoint(xc0, xc1), f64::midpoint(yc0, yc1));
        xc0 = f64::midpoint(x0, xc0);
        yc0 = f64::midpoint(y0, yc0);
        xc1 = f64::midpoint(xc1, x1);
        yc1 = f64::midpoint(yc1, y1);
        let left_mid = Point2d::new(f64::midpoint(xc0, mid.x), f64::midpoint(yc0, mid.y));
        let right_mid = Point2d::new(f64::midpoint(mid.x, xc1), f64::midpoint(mid.y, yc1));
        mid = Point2d::new(
            f64::midpoint(left_mid.x, right_mid.x),
            f64::midpoint(left_mid.y, right_mid.y),
        );
        if mid.x.is_nan() || mid.y.is_nan() {
            return 0;
        }
        Self::point_crossings_for_cubic(&PointCrossingsForCubicArgs {
            px,
            py,
            x0,
            y0,
            xc0_in: xc0,
            yc0_in: yc0,
            xc1_in: left_mid.x,
            yc1_in: left_mid.y,
            x1: mid.x,
            y1: mid.y,
            level: level + 1,
        }) + Self::point_crossings_for_cubic(&PointCrossingsForCubicArgs {
            px,
            py,
            x0: mid.x,
            y0: mid.y,
            xc0_in: right_mid.x,
            yc0_in: right_mid.y,
            xc1_in: xc1,
            yc1_in: yc1,
            x1,
            y1,
            level: level + 1,
        })
    }
}
