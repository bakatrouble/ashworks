// SPDX-License-Identifier: LGPL-3.0-or-later
//! `pointCrossingsForPath`/`rectCrossingsForPath`
//! statics split from `curve.rs` (Java `Curve`
//! static helpers; Java `PathIterator` ports as
//! `PathSegment` slices, and the missing-
//! initial-moveto `IllegalPathStateException`
//! ports as a panic).
#![expect(
    clippy::similar_names,
    reason = "exact comparison by design at these sites"
)]
#![expect(
    clippy::float_cmp,
    reason = "values at these sites are exact doubles; comparison is by exact value"
)]
#![expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]

use super::curve::Curve;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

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
        let (mut movx, mut movy) = (first.x, first.y);
        let (mut curx, mut cury) = (first.x, first.y);
        let mut crossings = 0_i32;
        for seg in &segments[1..] {
            match *seg {
                PathSegment::MoveTo(pt) => {
                    if cury != movy {
                        crossings += Self::point_crossings_for_line(px, py, curx, cury, movx, movy);
                    }
                    movx = pt.x;
                    curx = pt.x;
                    movy = pt.y;
                    cury = pt.y;
                }
                PathSegment::LineTo(pt) => {
                    crossings += Self::point_crossings_for_line(px, py, curx, cury, pt.x, pt.y);
                    curx = pt.x;
                    cury = pt.y;
                }
                PathSegment::QuadTo(ctrl, end) => {
                    crossings += Self::point_crossings_for_quad(
                        px, py, curx, cury, ctrl.x, ctrl.y, end.x, end.y, 0,
                    );
                    curx = end.x;
                    cury = end.y;
                }
                PathSegment::CubicTo(c1, c2, end) => {
                    crossings += Self::point_crossings_for_cubic(
                        px, py, curx, cury, c1.x, c1.y, c2.x, c2.y, end.x, end.y, 0,
                    );
                    curx = end.x;
                    cury = end.y;
                }
                PathSegment::Close => {
                    if cury != movy {
                        crossings += Self::point_crossings_for_line(px, py, curx, cury, movx, movy);
                    }
                    curx = movx;
                    cury = movy;
                }
            }
        }
        if cury != movy {
            crossings += Self::point_crossings_for_line(px, py, curx, cury, movx, movy);
        }
        crossings
    }

    /// Line point crossings (Java
    /// `pointCrossingsForLine`).
    #[must_use]
    pub fn point_crossings_for_line(px: f64, py: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> i32 {
        if py < y0 && py < y1 {
            return 0;
        }
        if py >= y0 && py >= y1 {
            return 0;
        }
        if px >= x0 && px >= x1 {
            return 0;
        }
        if px < x0 && px < x1 {
            return if y0 < y1 { 1 } else { -1 };
        }
        let xintercept = x0 + (py - y0) * (x1 - x0) / (y1 - y0);
        if px >= xintercept {
            return 0;
        }
        if y0 < y1 { 1 } else { -1 }
    }

    /// Quad point crossings (Java
    /// `pointCrossingsForQuad`).
    #[must_use]
    pub fn point_crossings_for_quad(
        px: f64,
        py: f64,
        x0: f64,
        y0: f64,
        xc_in: f64,
        yc_in: f64,
        x1: f64,
        y1: f64,
        level: i32,
    ) -> i32 {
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
            return Self::point_crossings_for_line(px, py, x0, y0, x1, y1);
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
        Self::point_crossings_for_quad(px, py, x0, y0, x0c, y0c, xc, yc, level + 1)
            + Self::point_crossings_for_quad(px, py, xc, yc, xc1, yc1, x1, y1, level + 1)
    }

    /// Cubic point crossings (Java
    /// `pointCrossingsForCubic`).
    #[must_use]
    pub fn point_crossings_for_cubic(
        px: f64,
        py: f64,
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
            return Self::point_crossings_for_line(px, py, x0, y0, x1, y1);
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
        Self::point_crossings_for_cubic(px, py, x0, y0, xc0, yc0, xc0m, yc0m, xmid, ymid, level + 1)
            + Self::point_crossings_for_cubic(
                px,
                py,
                xmid,
                ymid,
                xmc1,
                ymc1,
                xc1,
                yc1,
                x1,
                y1,
                level + 1,
            )
    }
}
