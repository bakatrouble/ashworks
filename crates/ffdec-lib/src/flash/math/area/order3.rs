// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Order3`
//! (cubic curve variant of `Curve`; `TforY`/
//! `refine` split into `order3_tfory`).

use std::cell::Cell;
use std::rc::Rc;

use super::curve::Curve;
use super::quadratic_equation::QuadraticEquation;
use crate::numconv::wrap_usize_i32;

/// Order-3 (cubic) curve data.
#[derive(Debug)]
pub struct Order3Curve {
    /// Start X (Java `x0`).
    pub x0: f64,
    /// Start Y (Java `y0`).
    pub y0: f64,
    /// First control X (Java `cx0`).
    pub cx0: f64,
    /// First control Y (Java `cy0`, clamped).
    pub cy0: f64,
    /// Second control X (Java `cx1`).
    pub cx1: f64,
    /// Second control Y (Java `cy1`, clamped).
    pub cy1: f64,
    /// End X (Java `x1`).
    pub x1: f64,
    /// End Y (Java `y1`).
    pub y1: f64,
    /// Min X (Java `xmin`).
    pub xmin: f64,
    /// Max X (Java `xmax`).
    pub xmax: f64,
    /// Travel direction (Java `direction`).
    pub direction: i32,
    xcoeff0: f64,
    xcoeff1: f64,
    xcoeff2: f64,
    xcoeff3: f64,
    ycoeff0: f64,
    ycoeff1: f64,
    ycoeff2: f64,
    ycoeff3: f64,
    // Java TforY memo cache (mutable via Cell:
    // curves are shared Rc values upstream).
    pub(super) tfory1: Cell<f64>,
    pub(super) yfort1: Cell<f64>,
    pub(super) tfory2: Cell<f64>,
    pub(super) yfort2: Cell<f64>,
    pub(super) tfory3: Cell<f64>,
    pub(super) yfort3: Cell<f64>,
}

impl Clone for Order3Curve {
    fn clone(&self) -> Self {
        Self {
            x0: self.x0,
            y0: self.y0,
            cx0: self.cx0,
            cy0: self.cy0,
            cx1: self.cx1,
            cy1: self.cy1,
            x1: self.x1,
            y1: self.y1,
            xmin: self.xmin,
            xmax: self.xmax,
            direction: self.direction,
            xcoeff0: self.xcoeff0,
            xcoeff1: self.xcoeff1,
            xcoeff2: self.xcoeff2,
            xcoeff3: self.xcoeff3,
            ycoeff0: self.ycoeff0,
            ycoeff1: self.ycoeff1,
            ycoeff2: self.ycoeff2,
            ycoeff3: self.ycoeff3,
            tfory1: Cell::new(self.tfory1.get()),
            yfort1: Cell::new(self.yfort1.get()),
            tfory2: Cell::new(self.tfory2.get()),
            yfort2: Cell::new(self.yfort2.get()),
            tfory3: Cell::new(self.tfory3.get()),
            yfort3: Cell::new(self.yfort3.get()),
        }
    }
}

/// Read-only inputs of [`new`].
pub struct Order3CurveInputs {
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0_in: f64,
    pub cx1: f64,
    pub cy1_in: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Order3Curve {
    /// New cubic curve (Java `Order3`; control
    /// Y values clamped into range).
    #[must_use]
    pub fn new(direction: i32, inputs: &Order3CurveInputs) -> Self {
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let cx0 = inputs.cx0;
        let cy0_in = inputs.cy0_in;
        let cx1 = inputs.cx1;
        let cy1_in = inputs.cy1_in;
        let x1 = inputs.x1;
        let y1 = inputs.y1;

        let mut cy0 = cy0_in;
        let mut cy1 = cy1_in;
        if cy0 < y0 {
            cy0 = y0;
        }
        if cy1 > y1 {
            cy1 = y1;
        }
        Self {
            x0,
            y0,
            cx0,
            cy0,
            cx1,
            cy1,
            x1,
            y1,
            xmin: x0.min(x1).min(cx0).min(cx1),
            xmax: x0.max(x1).max(cx0).max(cx1),
            direction,
            xcoeff0: x0,
            xcoeff1: (cx0 - x0) * 3.0,
            xcoeff2: (cx1 - cx0 - cx0 + x0) * 3.0,
            xcoeff3: x1 - (cx1 - cx0) * 3.0 - x0,
            ycoeff0: y0,
            ycoeff1: (cy0 - y0) * 3.0,
            ycoeff2: (cy1 - cy0 - cy0 + y0) * 3.0,
            ycoeff3: y1 - (cy1 - cy0) * 3.0 - y0,
            tfory1: Cell::new(0.0),
            yfort1: Cell::new(y0),
            tfory2: Cell::new(0.0),
            yfort2: Cell::new(y0),
            tfory3: Cell::new(0.0),
            yfort3: Cell::new(y0),
        }
    }

    /// X at `t` (Java `XforT`).
    #[must_use]
    pub fn x_for_t(&self, t: f64) -> f64 {
        (((self.xcoeff3 * t) + self.xcoeff2) * t + self.xcoeff1) * t + self.xcoeff0
    }

    /// Y at `t` (Java `YforT`).
    #[must_use]
    pub fn y_for_t(&self, t: f64) -> f64 {
        (((self.ycoeff3 * t) + self.ycoeff2) * t + self.ycoeff1) * t + self.ycoeff0
    }

    /// X derivative (Java `dXforT`).
    #[must_use]
    pub fn dx_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => (((self.xcoeff3 * t) + self.xcoeff2) * t + self.xcoeff1) * t + self.xcoeff0,
            1 => ((3.0 * self.xcoeff3 * t) + 2.0 * self.xcoeff2) * t + self.xcoeff1,
            2 => (6.0 * self.xcoeff3 * t) + 2.0 * self.xcoeff2,
            3 => 6.0 * self.xcoeff3,
            _ => 0.0,
        }
    }

    /// Y derivative (Java `dYforT`).
    #[must_use]
    pub fn dy_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => (((self.ycoeff3 * t) + self.ycoeff2) * t + self.ycoeff1) * t + self.ycoeff0,
            1 => ((3.0 * self.ycoeff3 * t) + 2.0 * self.ycoeff2) * t + self.ycoeff1,
            2 => (6.0 * self.ycoeff3 * t) + 2.0 * self.ycoeff2,
            3 => 6.0 * self.ycoeff3,
            _ => 0.0,
        }
    }

    /// Next vertical tangent parameter (Java
    /// `nextVertical`).
    #[must_use]
    pub fn next_vertical(&self, t0: f64, t1_in: f64) -> f64 {
        let mut eqn = [self.xcoeff1, 2.0 * self.xcoeff2, 3.0 * self.xcoeff3];
        let mut res = [0.0_f64; 3];
        let numroots = QuadraticEquation::solve(&mut eqn, &mut res);
        let mut t1 = t1_in;
        if numroots > 0 {
            for i in 0..numroots {
                let root = res[wrap_usize_i32(i)];
                if root > t0 && root < t1 {
                    t1 = root;
                }
            }
        }
        t1
    }

    /// Reversed curve (Java `getReversedCurve`).
    #[must_use]
    pub fn reversed(&self) -> Rc<Curve> {
        Rc::new(Curve::Order3(Order3Curve::new(
            -self.direction,
            &Order3CurveInputs {
                x0: self.x0,
                y0: self.y0,
                cx0: self.cx0,
                cy0_in: self.cy0,
                cx1: self.cx1,
                cy1_in: self.cy1,
                x1: self.x1,
                y1: self.y1,
            },
        )))
    }

    /// Sub-curve between Y bounds (Java
    /// `getSubCurve`; full-range identity handled
    /// by `Curve::sub_curve`).
    #[must_use]
    pub fn sub_curve(&self, ystart: f64, yend: f64, dir: i32) -> Rc<Curve> {
        let mut eqn = [0.0_f64; 14];
        eqn[0] = self.x0;
        eqn[1] = self.y0;
        eqn[2] = self.cx0;
        eqn[3] = self.cy0;
        eqn[4] = self.cx1;
        eqn[5] = self.cy1;
        eqn[6] = self.x1;
        eqn[7] = self.y1;
        let mut t0 = self.t_for_y(ystart);
        let mut t1 = self.t_for_y(yend);
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        if t1 < 1.0 {
            Self::split(&mut eqn, 0, t1);
        }
        let i = if t0 <= 0.0 {
            0
        } else {
            Self::split(&mut eqn, 0, t0 / t1);
            6
        };
        Rc::new(Curve::Order3(Order3Curve::new(
            dir,
            &Order3CurveInputs {
                x0: eqn[i],
                y0: ystart,
                cx0: eqn[i + 2],
                cy0_in: eqn[i + 3],
                cx1: eqn[i + 4],
                cy1_in: eqn[i + 5],
                x1: eqn[i + 6],
                y1: yend,
            },
        )))
    }

    /// Y coefficients (Java package fields used
    /// by `TforY` in `order3_tfory`).
    #[must_use]
    pub const fn ycoeffs(&self) -> (f64, f64, f64, f64) {
        (self.ycoeff0, self.ycoeff1, self.ycoeff2, self.ycoeff3)
    }
}
