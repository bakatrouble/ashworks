// SPDX-License-Identifier: LGPL-3.0-or-later
//! `rectCrossingsFor*` split from
//! `curve_crossings_path.rs` (Java `Curve`
//! rectangle-crossing statics).
#![expect(
    clippy::similar_names,
    reason = "exact comparison by design at these sites"
)]
#![expect(
    clippy::float_cmp,
    reason = "values at these sites are exact doubles; comparison is by exact value"
)]

use super::curve::{Curve, RECT_INTERSECTS};
use super::curve_rect_crossings_cubic::RectCrossingsForCubicArgs;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// Arguments for [`rect_crossings_for_quad`].
pub struct RectCrossingsForQuadArgs {
    pub crossings_in: i32,
    pub rxmin: f64,
    pub rymin: f64,
    pub rxmax: f64,
    pub rymax: f64,
    pub x0: f64,
    pub y0: f64,
    pub xc_in: f64,
    pub yc_in: f64,
    pub x1: f64,
    pub y1: f64,
    pub level: i32,
}

/// Arguments for [`rect_crossings_for_line`].
pub struct RectCrossingsForLineArgs {
    pub crossings_in: i32,
    pub rxmin: f64,
    pub rymin: f64,
    pub rxmax: f64,
    pub rymax: f64,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Mutable walk state of `rect_crossings_for_path`.
struct RectWalkState {
    crossings: i32,
    rxmin: f64,
    rymin: f64,
    rxmax: f64,
    rymax: f64,
    movx: f64,
    movy: f64,
    curx: f64,
    cury: f64,
}

impl RectWalkState {
    fn close_to_mov(&mut self) {
        if self.curx != self.movx || self.cury != self.movy {
            self.crossings = Curve::rect_crossings_for_line(&RectCrossingsForLineArgs {
                crossings_in: self.crossings,
                rxmin: self.rxmin,
                rymin: self.rymin,
                rxmax: self.rxmax,
                rymax: self.rymax,
                x0: self.curx,
                y0: self.cury,
                x1: self.movx,
                y1: self.movy,
            });
        }
    }

    fn advance_segment(&mut self, seg: &PathSegment) {
        match *seg {
            PathSegment::MoveTo(pt) => {
                self.close_to_mov();
                self.movx = pt.x;
                self.curx = pt.x;
                self.movy = pt.y;
                self.cury = pt.y;
            }
            PathSegment::LineTo(pt) => {
                self.crossings = Curve::rect_crossings_for_line(&RectCrossingsForLineArgs {
                    crossings_in: self.crossings,
                    rxmin: self.rxmin,
                    rymin: self.rymin,
                    rxmax: self.rxmax,
                    rymax: self.rymax,
                    x0: self.curx,
                    y0: self.cury,
                    x1: pt.x,
                    y1: pt.y,
                });
                self.curx = pt.x;
                self.cury = pt.y;
            }
            PathSegment::QuadTo(ctrl, end) => {
                self.crossings = Curve::rect_crossings_for_quad(&RectCrossingsForQuadArgs {
                    crossings_in: self.crossings,
                    rxmin: self.rxmin,
                    rymin: self.rymin,
                    rxmax: self.rxmax,
                    rymax: self.rymax,
                    x0: self.curx,
                    y0: self.cury,
                    xc_in: ctrl.x,
                    yc_in: ctrl.y,
                    x1: end.x,
                    y1: end.y,
                    level: 0,
                });
                self.curx = end.x;
                self.cury = end.y;
            }
            PathSegment::CubicTo(c1, c2, end) => {
                self.crossings = Curve::rect_crossings_for_cubic(&RectCrossingsForCubicArgs {
                    crossings_in: self.crossings,
                    rxmin: self.rxmin,
                    rymin: self.rymin,
                    rxmax: self.rxmax,
                    rymax: self.rymax,
                    x0: self.curx,
                    y0: self.cury,
                    xc0_in: c1.x,
                    yc0_in: c1.y,
                    xc1_in: c2.x,
                    yc1_in: c2.y,
                    x1: end.x,
                    y1: end.y,
                    level: 0,
                });
                self.curx = end.x;
                self.cury = end.y;
            }
            PathSegment::Close => {
                self.close_to_mov();
                self.curx = self.movx;
                self.cury = self.movy;
            }
        }
    }
}

impl Curve {
    /// Rect crossings for a path (Java
    /// `rectCrossingsForPath`).
    #[must_use]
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
        Self::rect_crossings_walk(segments, rxmin, rymin, rxmax, rymax, first.x, first.y)
    }

    /// Walk phase of [`Self::rect_crossings_for_path`]:
    /// per-segment dispatch from the first MoveTo point.
    fn rect_crossings_walk(
        segments: &[PathSegment],
        rxmin: f64,
        rymin: f64,
        rxmax: f64,
        rymax: f64,
        first_x: f64,
        first_y: f64,
    ) -> i32 {
        let mut state = RectWalkState {
            crossings: 0,
            rxmin,
            rymin,
            rxmax,
            rymax,
            movx: first_x,
            movy: first_y,
            curx: first_x,
            cury: first_y,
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
    #[expect(
        clippy::cognitive_complexity,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    pub fn rect_crossings_for_line(args: &RectCrossingsForLineArgs) -> i32 {
        let RectCrossingsForLineArgs {
            crossings_in,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            x1,
            y1,
        } = *args;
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
    pub fn rect_crossings_for_quad(args: &RectCrossingsForQuadArgs) -> i32 {
        let RectCrossingsForQuadArgs {
            crossings_in,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc_in,
            yc_in,
            x1,
            y1,
            level,
        } = *args;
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
            return Self::rect_crossings_for_line(&RectCrossingsForLineArgs {
                crossings_in: crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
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
        crossings = Self::rect_crossings_for_quad(&RectCrossingsForQuadArgs {
            crossings_in: crossings,
            rxmin,
            rymin,
            rxmax,
            rymax,
            x0,
            y0,
            xc_in: x0c,
            yc_in: y0c,
            x1: xc,
            y1: yc,
            level: level + 1,
        });
        if crossings != RECT_INTERSECTS {
            crossings = Self::rect_crossings_for_quad(&RectCrossingsForQuadArgs {
                crossings_in: crossings,
                rxmin,
                rymin,
                rxmax,
                rymax,
                x0: xc,
                y0: yc,
                xc_in: xc1,
                yc_in: yc1,
                x1,
                y1,
                level: level + 1,
            });
        }
        crossings
    }
}
