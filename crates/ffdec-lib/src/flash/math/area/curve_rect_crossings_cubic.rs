// SPDX-License-Identifier: LGPL-3.0-or-later
//! Cubic rectangle-crossings statics split from
//! `curve_rect_crossings` (Java `Curve`
//! rectangle-crossing statics).
use super::curve::{Curve, RECT_INTERSECTS};
use super::curve_rect_crossings::RectCrossingsForLineInputs;
use crate::flash::math::point2d::{Point2d, Rect2d};

/// Arguments for the early-exit phase of
/// `rect_crossings_for_cubic`.
/// Read-only inputs of [`rect_cubic_early_exit`].
struct RectCubicEarlyExitInputs {
    pub crossings: i32,
    pub bounds: Rect2d,
    pub x0: f64,
    pub y0: f64,
    pub xc0: f64,
    pub yc0: f64,
    pub xc1: f64,
    pub yc1: f64,
}

/// Read-only inputs of [`rect_crossings_for_cubic`].
pub struct RectCrossingsForCubicInputs {
    pub crossings_in: i32,
    pub bounds: Rect2d,
    pub x0: f64,
    pub y0: f64,
    pub xc0_in: f64,
    pub yc0_in: f64,
    pub xc1_in: f64,
    pub yc1_in: f64,
}

impl Curve {
    fn rect_cubic_early_exit(
        x1: f64,
        y1: f64,
        level: i32,
        inputs: &RectCubicEarlyExitInputs,
    ) -> Option<i32> {
        let crossings_in = inputs.crossings;
        let bounds = inputs.bounds;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let xc0 = inputs.xc0;
        let yc0 = inputs.yc0;
        let xc1 = inputs.xc1;
        let yc1 = inputs.yc1;

        let mut crossings = crossings_in;
        if (y0 >= bounds.max_y()
            && yc0 >= bounds.max_y()
            && yc1 >= bounds.max_y()
            && y1 >= bounds.max_y())
            || (y0 <= bounds.min_y()
                && yc0 <= bounds.min_y()
                && yc1 <= bounds.min_y()
                && y1 <= bounds.min_y())
        {
            return Some(crossings);
        }
        if x0 <= bounds.min_x()
            && xc0 <= bounds.min_x()
            && xc1 <= bounds.min_x()
            && x1 <= bounds.min_x()
        {
            return Some(crossings);
        }
        if x0 >= bounds.max_x()
            && xc0 >= bounds.max_x()
            && xc1 >= bounds.max_x()
            && x1 >= bounds.max_x()
        {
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
            return Some(crossings);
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
            return Some(RECT_INTERSECTS);
        }
        if level > 52 {
            return Some(Self::rect_crossings_for_line(&RectCrossingsForLineInputs {
                crossings_in: crossings,
                bounds,
                x0,
                y0,
                x1,
                y1,
            }));
        }
        None
    }

    #[must_use]
    pub fn rect_crossings_for_cubic(
        x1: f64,
        y1: f64,
        level: i32,
        inputs: &RectCrossingsForCubicInputs,
    ) -> i32 {
        let crossings_in = inputs.crossings_in;
        let bounds = inputs.bounds;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let xc0_in = inputs.xc0_in;
        let yc0_in = inputs.yc0_in;
        let xc1_in = inputs.xc1_in;
        let yc1_in = inputs.yc1_in;

        let mut crossings = crossings_in;
        let (mut xc0, mut yc0, mut xc1, mut yc1) = (xc0_in, yc0_in, xc1_in, yc1_in);
        if let Some(done) = Self::rect_cubic_early_exit(
            x1,
            y1,
            level,
            &RectCubicEarlyExitInputs {
                crossings,
                bounds,
                x0,
                y0,
                xc0,
                yc0,
                xc1,
                yc1,
            },
        ) {
            return done;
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
        crossings = Self::rect_crossings_for_cubic(
            mid.x,
            mid.y,
            level + 1,
            &RectCrossingsForCubicInputs {
                crossings_in: crossings,
                bounds,
                x0,
                y0,
                xc0_in: xc0,
                yc0_in: yc0,
                xc1_in: left_mid.x,
                yc1_in: left_mid.y,
            },
        );
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_cubic(
                x1,
                y1,
                level + 1,
                &RectCrossingsForCubicInputs {
                    crossings_in: crossings,
                    bounds,
                    x0: mid.x,
                    y0: mid.y,
                    xc0_in: right_mid.x,
                    yc0_in: right_mid.y,
                    xc1_in: xc1,
                    yc1_in: yc1,
                },
            );
        }
        crossings
    }
}
