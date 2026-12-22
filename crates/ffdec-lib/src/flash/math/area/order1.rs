// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Order1`
//! (line curve variant of `Curve`; the
//! `compareTo` fast path lives in `curve.rs`
//! dispatch).
#![expect(
    clippy::float_cmp,
    reason = "linear-order area solve branches on the exactly-zero denominator of the degenerate segment"
)]

use std::rc::Rc;

use super::curve::Curve;

/// Order-1 (line) curve data; endpoints are
/// stored top-to-bottom (Java `x0,y0` top,
/// `x1,y1` bottom) plus the travel direction.
#[derive(Debug, Clone, Copy)]
pub struct Order1Curve {
    /// Top X (Java `x0`).
    pub x0: f64,
    /// Top Y (Java `y0`).
    pub y0: f64,
    /// Bottom X (Java `x1`).
    pub x1: f64,
    /// Bottom Y (Java `y1`).
    pub y1: f64,
    /// Min X (Java `xmin`).
    pub xmin: f64,
    /// Max X (Java `xmax`).
    pub xmax: f64,
    /// Travel direction (Java `direction`).
    pub direction: i32,
}

impl Order1Curve {
    /// New line curve (Java `Order1`).
    #[must_use]
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64, direction: i32) -> Self {
        let (xmin, xmax) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
        Self {
            x0,
            y0,
            x1,
            y1,
            xmin,
            xmax,
            direction,
        }
    }

    /// X at `y` (Java `XforY`).
    #[must_use]
    pub fn x_for_y(&self, y: f64) -> f64 {
        if self.x0 == self.x1 || y <= self.y0 {
            return self.x0;
        }
        if y >= self.y1 {
            return self.x1;
        }
        self.x0 + (y - self.y0) * (self.x1 - self.x0) / (self.y1 - self.y0)
    }

    /// Parameter at `y` (Java `TforY`).
    #[must_use]
    pub fn t_for_y(&self, y: f64) -> f64 {
        if y <= self.y0 {
            return 0.0;
        }
        if y >= self.y1 {
            return 1.0;
        }
        (y - self.y0) / (self.y1 - self.y0)
    }

    /// X at `t` (Java `XforT`).
    #[must_use]
    pub fn x_for_t(&self, t: f64) -> f64 {
        self.x0 + t * (self.x1 - self.x0)
    }

    /// Y at `t` (Java `YforT`).
    #[must_use]
    pub fn y_for_t(&self, t: f64) -> f64 {
        self.y0 + t * (self.y1 - self.y0)
    }

    /// X derivative (Java `dXforT`).
    #[must_use]
    pub fn dx_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => self.x0 + t * (self.x1 - self.x0),
            1 => self.x1 - self.x0,
            _ => 0.0,
        }
    }

    /// Y derivative (Java `dYforT`).
    #[must_use]
    pub fn dy_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => self.y0 + t * (self.y1 - self.y0),
            1 => self.y1 - self.y0,
            _ => 0.0,
        }
    }

    /// Reversed curve (Java `getReversedCurve`).
    #[must_use]
    pub fn reversed(&self) -> Rc<Curve> {
        Rc::new(Curve::Order1(Self::new(
            self.x0,
            self.y0,
            self.x1,
            self.y1,
            -self.direction,
        )))
    }

    /// Sub-curve between Y bounds (Java
    /// `getSubCurve`).
    #[must_use]
    pub fn sub_curve(&self, ystart: f64, yend: f64, dir: i32) -> Rc<Curve> {
        if self.x0 == self.x1 {
            return Rc::new(Curve::Order1(Self::new(
                self.x0, ystart, self.x1, yend, dir,
            )));
        }
        let num = self.x0 - self.x1;
        let denom = self.y0 - self.y1;
        let xstart = self.x0 + (ystart - self.y0) * num / denom;
        let xend = self.x0 + (yend - self.y0) * num / denom;
        Rc::new(Curve::Order1(Order1Curve::new(
            xstart, ystart, xend, yend, dir,
        )))
    }

    /// Line/line ordering (Java `Order1.compareTo`).
    pub fn compare_to_line(&self, other: &Self, yrange: &mut [f64; 2]) -> i32 {
        assert!(yrange[1] > yrange[0], "yrange already screwed up...");
        yrange[1] = yrange[1].min(self.y1).min(other.y1);
        assert!(
            yrange[1] > yrange[0],
            "backstepping from {} to {}",
            yrange[0],
            yrange[1]
        );
        if self.xmax <= other.xmin {
            return if self.xmin == other.xmax { 0 } else { -1 };
        }
        if self.xmin >= other.xmax {
            return 1;
        }
        let dxa = self.x1 - self.x0;
        let dya = self.y1 - self.y0;
        let dxb = other.x1 - other.x0;
        let dyb = other.y1 - other.y0;
        let denom = dxb * dya - dxa * dyb;
        let y: f64 = if denom == 0.0 {
            // Lines are parallel: choose any common y for comparison.
            self.y0.max(other.y0)
        } else {
            let num = (self.x0 - other.x0) * dya * dyb - self.y0 * dxa * dyb + other.y0 * dxb * dya;
            let mut yv = num / denom;
            if yv <= yrange[0] {
                yv = self.y1.min(other.y1);
            } else {
                if yv < yrange[1] {
                    yrange[1] = yv;
                }
                yv = self.y0.max(other.y0);
            }
            yv
        };
        Curve::order_of(self.x_for_y(y), other.x_for_y(y))
    }
}
