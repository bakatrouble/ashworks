// SPDX-License-Identifier: LGPL-3.0-or-later
//! `rectCrossingsFor*` split from
//! `curve_crossings_path.rs` (Java `Curve`
//! rectangle-crossing statics).
#![allow(
    clippy::similar_names,
    reason = "Java source preserved verbatim in this port"
)]
#![allow(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]
#![allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java statics signatures"
)]

use super::curve::{Curve, RECT_INTERSECTS};
use crate::flash::xfl::shapefixer::path_area::PathSegment;

impl Curve {
    /// Rect crossings for a path (Java
    /// `rectCrossingsForPath`).
    #[must_use]
    #[allow(
        clippy::cognitive_complexity,
        reason = "mirrors Java rectCrossingsForPath dispatch loop"
    )]
    pub fn rect_crossings_for_path(
        segments: &[PathSegment],
        rxmin: f64,
        rymin: f64,
        rxmax: f64,
        rymax: f64,
    ) -> i32 {
        if rxmax <= rxmin || rymax <= rymin {
            return 0;
        }
        if segments.is_empty() {
            return 0;
        }
        let PathSegment::MoveTo(first) = segments[0] else {
            panic!("missing initial moveto in path definition");
        };
        let (mut movx, mut movy) = (first.x, first.y);
        let (mut curx, mut cury) = (first.x, first.y);
        let mut crossings = 0_i32;
        for seg in &segments[1..] {
            if crossings == RECT_INTERSECTS {
                break;
            }
            match *seg {
                PathSegment::MoveTo(pt) => {
                    if curx != movx || cury != movy {
                        crossings = Self::rect_crossings_for_line(
                            crossings, rxmin, rymin, rxmax, rymax, curx, cury, movx, movy,
                        );
                    }
                    movx = pt.x;
                    curx = pt.x;
                    movy = pt.y;
                    cury = pt.y;
                }
                PathSegment::LineTo(pt) => {
                    crossings = Self::rect_crossings_for_line(
                        crossings, rxmin, rymin, rxmax, rymax, curx, cury, pt.x, pt.y,
                    );
                    curx = pt.x;
                    cury = pt.y;
                }
                PathSegment::QuadTo(ctrl, end) => {
                    crossings = Self::rect_crossings_for_quad(
                        crossings, rxmin, rymin, rxmax, rymax, curx, cury, ctrl.x, ctrl.y, end.x,
                        end.y, 0,
                    );
                    curx = end.x;
                    cury = end.y;
                }
                PathSegment::CubicTo(c1, c2, end) => {
                    crossings = Self::rect_crossings_for_cubic(
                        crossings, rxmin, rymin, rxmax, rymax, curx, cury, c1.x, c1.y, c2.x, c2.y,
                        end.x, end.y, 0,
                    );
                    curx = end.x;
                    cury = end.y;
                }
                PathSegment::Close => {
                    if curx != movx || cury != movy {
                        crossings = Self::rect_crossings_for_line(
                            crossings, rxmin, rymin, rxmax, rymax, curx, cury, movx, movy,
                        );
                    }
                    curx = movx;
                    cury = movy;
                }
            }
        }
        if crossings != RECT_INTERSECTS && (curx != movx || cury != movy) {
            crossings = Self::rect_crossings_for_line(
                crossings, rxmin, rymin, rxmax, rymax, curx, cury, movx, movy,
            );
        }
        crossings
    }

    /// Line rect crossings (Java
    /// `rectCrossingsForLine`).
    #[must_use]
    #[allow(
        clippy::cognitive_complexity,
        reason = "mirrors Java rectCrossingsForLine branch structure"
    )]
    pub fn rect_crossings_for_line(
        crossings_in: i32,
        rxmin: f64,
        rymin: f64,
        rxmax: f64,
        rymax: f64,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
    ) -> i32 {
        let mut crossings = crossings_in;
        if (y0 >= rymax && y1 >= rymax) || (y0 <= rymin && y1 <= rymin) {
            return crossings;
        }
        if x0 <= rxmin && x1 <= rxmin {
            return crossings;
        }
        if x0 >= rxmax && x1 >= rxmax {
            if y0 < y1 {
                if y0 <= rymin {
                    crossings += 1;
                }
                if y1 >= rymax {
                    crossings += 1;
                }
            } else if y1 < y0 {
                if y1 <= rymin {
                    crossings -= 1;
                }
                if y0 >= rymax {
                    crossings -= 1;
                }
            }
            return crossings;
        }
        if (x0 > rxmin && x0 < rxmax && y0 > rymin && y0 < rymax)
            || (x1 > rxmin && x1 < rxmax && y1 > rymin && y1 < rymax)
        {
            return RECT_INTERSECTS;
        }
        let mut xi0 = x0;
        if y0 < rymin {
            xi0 += (rymin - y0) * (x1 - x0) / (y1 - y0);
        } else if y0 > rymax {
            xi0 += (rymax - y0) * (x1 - x0) / (y1 - y0);
        }
        let mut xi1 = x1;
        if y1 < rymin {
            xi1 += (rymin - y1) * (x0 - x1) / (y0 - y1);
        } else if y1 > rymax {
            xi1 += (rymax - y1) * (x0 - x1) / (y0 - y1);
        }
        if xi0 <= rxmin && xi1 <= rxmin {
            return crossings;
        }
        if xi0 >= rxmax && xi1 >= rxmax {
            if y0 < y1 {
                if y0 <= rymin {
                    crossings += 1;
                }
                if y1 >= rymax {
                    crossings += 1;
                }
            } else if y1 < y0 {
                if y1 <= rymin {
                    crossings -= 1;
                }
                if y0 >= rymax {
                    crossings -= 1;
                }
            }
            return crossings;
        }
        RECT_INTERSECTS
    }

    /// Quad rect crossings (Java
    /// `rectCrossingsForQuad`).
    #[must_use]
    pub fn rect_crossings_for_quad(
        crossings_in: i32,
        rxmin: f64,
        rymin: f64,
        rxmax: f64,
        rymax: f64,
        x0: f64,
        y0: f64,
        xc_in: f64,
        yc_in: f64,
        x1: f64,
        y1: f64,
        level: i32,
    ) -> i32 {
        let mut crossings = crossings_in;
        let (mut xc, mut yc) = (xc_in, yc_in);
        if (y0 >= rymax && yc >= rymax && y1 >= rymax)
            || (y0 <= rymin && yc <= rymin && y1 <= rymin)
        {
            return crossings;
        }
        if x0 <= rxmin && xc <= rxmin && x1 <= rxmin {
            return crossings;
        }
        if x0 >= rxmax && xc >= rxmax && x1 >= rxmax {
            if y0 < y1 {
                if y0 <= rymin && y1 > rymin {
                    crossings += 1;
                }
                if y0 < rymax && y1 >= rymax {
                    crossings += 1;
                }
            } else if y1 < y0 {
                if y1 <= rymin && y0 > rymin {
                    crossings -= 1;
                }
                if y1 < rymax && y0 >= rymax {
                    crossings -= 1;
                }
            }
            return crossings;
        }
        if (x0 < rxmax && x0 > rxmin && y0 < rymax && y0 > rymin)
            || (x1 < rxmax && x1 > rxmin && y1 < rymax && y1 > rymin)
        {
            return RECT_INTERSECTS;
        }
        if level > 52 {
            return Self::rect_crossings_for_line(
                crossings, rxmin, rymin, rxmax, rymax, x0, y0, x1, y1,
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
        crossings = Self::rect_crossings_for_quad(
            crossings,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            x0c,
            y0c,
            xc,
            yc,
            level + 1,
        );
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_quad(
                crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
                xc,
                yc,
                xc1,
                yc1,
                x1,
                y1,
                level + 1,
            );
        }
        crossings
    }

    /// Cubic rect crossings (Java
    /// `rectCrossingsForCubic`).
    #[must_use]
    pub fn rect_crossings_for_cubic(
        crossings_in: i32,
        rxmin: f64,
        rymin: f64,
        rxmax: f64,
        rymax: f64,
        x0: f64,
        y0: f64,
        xc0_in: f64,
        yc0_in: f64,
        xc1_in: f64,
        yc1_in: f64,
        x1: f64,
        y1: f64,
        level: i32,
    ) -> i32 {
        let mut crossings = crossings_in;
        let (mut xc0, mut yc0, mut xc1, mut yc1) = (xc0_in, yc0_in, xc1_in, yc1_in);
        if (y0 >= rymax && yc0 >= rymax && yc1 >= rymax && y1 >= rymax)
            || (y0 <= rymin && yc0 <= rymin && yc1 <= rymin && y1 <= rymin)
        {
            return crossings;
        }
        if x0 <= rxmin && xc0 <= rxmin && xc1 <= rxmin && x1 <= rxmin {
            return crossings;
        }
        if x0 >= rxmax && xc0 >= rxmax && xc1 >= rxmax && x1 >= rxmax {
            if y0 < y1 {
                if y0 <= rymin && y1 > rymin {
                    crossings += 1;
                }
                if y0 < rymax && y1 >= rymax {
                    crossings += 1;
                }
            } else if y1 < y0 {
                if y1 <= rymin && y0 > rymin {
                    crossings -= 1;
                }
                if y1 < rymax && y0 >= rymax {
                    crossings -= 1;
                }
            }
            return crossings;
        }
        if (x0 > rxmin && x0 < rxmax && y0 > rymin && y0 < rymax)
            || (x1 > rxmin && x1 < rxmax && y1 > rymin && y1 < rymax)
        {
            return RECT_INTERSECTS;
        }
        if level > 52 {
            return Self::rect_crossings_for_line(
                crossings, rxmin, rymin, rxmax, rymax, x0, y0, x1, y1,
            );
        }
        let mut xmid = f64::midpoint(xc0, xc1);
        let mut ymid = f64::midpoint(yc0, yc1);
        xc0 = f64::midpoint(x0, xc0);
        yc0 = f64::midpoint(y0, yc0);
        xc1 = f64::midpoint(xc1, x1);
        yc1 = f64::midpoint(yc1, y1);
        let xc0m = f64::midpoint(xc0, xmid);
        let yc0m = f64::midpoint(yc0, ymid);
        let xmc1 = f64::midpoint(xmid, xc1);
        let ymc1 = f64::midpoint(ymid, yc1);
        xmid = f64::midpoint(xc0m, xmc1);
        ymid = f64::midpoint(yc0m, ymc1);
        if xmid.is_nan() || ymid.is_nan() {
            return 0;
        }
        crossings = Self::rect_crossings_for_cubic(
            crossings,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc0,
            yc0,
            xc0m,
            yc0m,
            xmid,
            ymid,
            level + 1,
        );
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_cubic(
                crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
                xmid,
                ymid,
                xmc1,
                ymc1,
                xc1,
                yc1,
                x1,
                y1,
                level + 1,
            );
        }
        crossings
    }
}
