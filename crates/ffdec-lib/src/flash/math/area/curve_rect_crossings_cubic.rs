// SPDX-License-Identifier: LGPL-3.0-or-later
//! Cubic rectangle-crossings statics split from
//! `curve_rect_crossings` (Java `Curve`
//! rectangle-crossing statics).
#![expect(
    clippy::similar_names,
    reason = "exact comparison by design at these sites"
)]

use super::curve::{Curve, RECT_INTERSECTS};
use super::curve_rect_crossings::RectCrossingsForLineArgs;

/// Arguments for the early-exit phase of
/// `rect_crossings_for_cubic`.
struct RectCubicEarlyExitArgs {
    pub crossings: i32,
    pub rxmin: f64,
    pub rymin: f64,
    pub rxmax: f64,
    pub rymax: f64,
    pub x0: f64,
    pub y0: f64,
    pub xc0: f64,
    pub yc0: f64,
    pub xc1: f64,
    pub yc1: f64,
    pub x1: f64,
    pub y1: f64,
    pub level: i32,
}

pub struct RectCrossingsForCubicArgs {
    pub crossings_in: i32,
    pub rxmin: f64,
    pub rymin: f64,
    pub rxmax: f64,
    pub rymax: f64,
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

impl Curve {
    fn rect_cubic_early_exit(args: &RectCubicEarlyExitArgs) -> Option<i32> {
        let RectCubicEarlyExitArgs {
            crossings: crossings_in,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc0,
            yc0,
            xc1,
            yc1,
            x1,
            y1,
            level,
        } = *args;
        let mut crossings = crossings_in;
        if (y0 >= rymax && yc0 >= rymax && yc1 >= rymax && y1 >= rymax)
            || (y0 <= rymin && yc0 <= rymin && yc1 <= rymin && y1 <= rymin)
        {
            return Some(crossings);
        }
        if x0 <= rxmin && xc0 <= rxmin && xc1 <= rxmin && x1 <= rxmin {
            return Some(crossings);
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
            return Some(crossings);
        }
        if (x0 > rxmin && x0 < rxmax && y0 > rymin && y0 < rymax)
            || (x1 > rxmin && x1 < rxmax && y1 > rymin && y1 < rymax)
        {
            return Some(RECT_INTERSECTS);
        }
        if level > 52 {
            return Some(Self::rect_crossings_for_line(&RectCrossingsForLineArgs {
                crossings_in: crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
                x0,
                y0,
                x1,
                y1,
            }));
        }
        None
    }

    #[must_use]
    pub fn rect_crossings_for_cubic(args: &RectCrossingsForCubicArgs) -> i32 {
        let RectCrossingsForCubicArgs {
            crossings_in,
            rxmin,
            rymin,
            rxmax,
            rymax,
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
        let mut crossings = crossings_in;
        let (mut xc0, mut yc0, mut xc1, mut yc1) = (xc0_in, yc0_in, xc1_in, yc1_in);
        if let Some(done) = Self::rect_cubic_early_exit(&RectCubicEarlyExitArgs {
            crossings,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc0,
            yc0,
            xc1,
            yc1,
            x1,
            y1,
            level,
        }) {
            return done;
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
        crossings = Self::rect_crossings_for_cubic(&RectCrossingsForCubicArgs {
            crossings_in: crossings,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc0_in: xc0,
            yc0_in: yc0,
            xc1_in: xc0m,
            yc1_in: yc0m,
            x1: xmid,
            y1: ymid,
            level: level + 1,
        });
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_cubic(&RectCrossingsForCubicArgs {
                crossings_in: crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
                x0: xmid,
                y0: ymid,
                xc0_in: xmc1,
                yc0_in: ymc1,
                xc1_in: xc1,
                yc1_in: yc1,
                x1,
                y1,
                level: level + 1,
            });
        }
        crossings
    }
}
