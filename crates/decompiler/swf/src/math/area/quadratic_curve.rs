// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Order2`
//! (quadratic curve variant of `Curve`).
use std::rc::Rc;

use super::curve::{Curve, INCREASING};

/// Order-2 (quadratic) curve data.
#[derive(Debug, Clone, Copy)]
pub struct Order2Curve {
    /// Start X (Java `x0`, top).
    pub x0: f64,
    /// Start Y (Java `y0`, top).
    pub y0: f64,
    /// Control X (Java `cx0`).
    pub cx0: f64,
    /// Control Y (Java `cy0`, clamped in-range).
    pub cy0: f64,
    /// End X (Java `x1`, bottom).
    pub x1: f64,
    /// End Y (Java `y1`, bottom).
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
    ycoeff0: f64,
    ycoeff1: f64,
    ycoeff2: f64,
}

/// Arguments for [`add_instance`].
pub struct AddInstanceInputs<'a1> {
    pub curves: &'a1 mut Vec<Rc<Curve>>,
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub x1: f64,
    pub y1: f64,
    pub direction: i32,
}

/// Read-only inputs of [`insert`].
pub struct Order2InsertInputs<'a> {
    pub curves: &'a mut Vec<Rc<Curve>>,
    pub coords_in: &'a [f64],
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Order2Curve {
    /// New quadratic curve (Java `Order2`;
    /// control Y clamped into the Y range).
    #[must_use]
    pub fn new(x0: f64, y0: f64, cx0: f64, cy0_in: f64, x1: f64, y1: f64, direction: i32) -> Self {
        let mut cy0 = cy0_in;
        if cy0 < y0 {
            cy0 = y0;
        } else if cy0 > y1 {
            cy0 = y1;
        }
        Self {
            x0,
            y0,
            cx0,
            cy0,
            x1,
            y1,
            xmin: x0.min(x1).min(cx0),
            xmax: x0.max(x1).max(cx0),
            direction,
            xcoeff0: x0,
            xcoeff1: cx0 + cx0 - x0 - x0,
            xcoeff2: x0 - cx0 - cx0 + x1,
            ycoeff0: y0,
            ycoeff1: cy0 + cy0 - y0 - y0,
            ycoeff2: y0 - cy0 - cy0 + y1,
        }
    }

    /// Inserts a quadratic into `curves`, splitting
    /// at horizontal tangents (Java
    /// `Order2.insert` + `addInstance`; `coords`
    /// holds `[cx, cy, x1, y1, ...]` scratch).
    pub fn insert(direction: i32, inputs: &mut Order2InsertInputs<'_>) {
        let curves = &mut *inputs.curves;
        let coords_in = inputs.coords_in;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let cx0 = inputs.cx0;
        let cy0 = inputs.cy0;
        let x1 = inputs.x1;
        let y1 = inputs.y1;

        let mut tmp = [0.0_f64; 10];
        let numparams = Self::get_horizontal_params(y0, cy0, y1, &mut tmp);
        if numparams == 0 {
            Self::add_instance(AddInstanceInputs {
                curves,
                x0,
                y0,
                cx0,
                cy0,
                x1,
                y1,
                direction,
            });
            return;
        }
        let t = tmp[0];
        tmp[0] = x0;
        tmp[1] = y0;
        tmp[2] = cx0;
        tmp[3] = cy0;
        tmp[4] = x1;
        tmp[5] = y1;
        let _ = coords_in;
        Self::split(&mut tmp, 0, t);
        let i0 = if direction == INCREASING { 0 } else { 4 };
        let i1 = 4 - i0;
        Self::add_instance(AddInstanceInputs {
            curves,
            x0: tmp[i0],
            y0: tmp[i0 + 1],
            cx0: tmp[i0 + 2],
            cy0: tmp[i0 + 3],
            x1: tmp[i0 + 4],
            y1: tmp[i0 + 5],
            direction,
        });
        Self::add_instance(AddInstanceInputs {
            curves,
            x0: tmp[i1],
            y0: tmp[i1 + 1],
            cx0: tmp[i1 + 2],
            cy0: tmp[i1 + 3],
            x1: tmp[i1 + 4],
            y1: tmp[i1 + 5],
            direction,
        });
    }

    /// Adds one monotonic instance (Java
    /// `addInstance`; horizontal pieces dropped).
    pub fn add_instance(args: AddInstanceInputs<'_>) {
        let AddInstanceInputs {
            curves,
            x0,
            y0,
            cx0,
            cy0,
            x1,
            y1,
            direction,
        } = args;
        if y0 > y1 {
            curves.push(Rc::new(Curve::Order2(Order2Curve::new(
                x1, y1, cx0, cy0, x0, y0, -direction,
            ))));
        } else if y1 > y0 {
            curves.push(Rc::new(Curve::Order2(Order2Curve::new(
                x0, y0, cx0, cy0, x1, y1, direction,
            ))));
        }
    }

    /// Horizontal parameter count (Java
    /// `getHorizontalParams`).
    #[must_use]
    pub fn get_horizontal_params(c0_in: f64, cp: f64, c1_in: f64, ret: &mut [f64]) -> i32 {
        if c0_in <= cp && cp <= c1_in {
            return 0;
        }
        let c0 = c0_in - cp;
        let c1 = c1_in - cp;
        let denom = c0 + c1;
        if denom == 0.0 {
            return 0;
        }
        let t = c0 / denom;
        if t <= 0.0 || t >= 1.0 {
            return 0;
        }
        ret[0] = t;
        1
    }

    /// Splits the quadratic at `coords[pos..]`
    /// (Java `split`).
    pub fn split(coords: &mut [f64], pos: usize, t: f64) {
        coords[pos + 8] = coords[pos + 4];
        coords[pos + 9] = coords[pos + 5];
        let cx = coords[pos + 2];
        let cy = coords[pos + 3];
        let x1n = cx + (coords[pos + 8] - cx) * t;
        let y1n = cy + (coords[pos + 9] - cy) * t;
        let x0 = coords[pos];
        let y0 = coords[pos + 1];
        let x0n = x0 + (cx - x0) * t;
        let y0n = y0 + (cy - y0) * t;
        let cxn = x0n + (x1n - x0n) * t;
        let cyn = y0n + (y1n - y0n) * t;
        coords[pos + 2] = x0n;
        coords[pos + 3] = y0n;
        coords[pos + 4] = cxn;
        coords[pos + 5] = cyn;
        coords[pos + 6] = x1n;
        coords[pos + 7] = y1n;
    }

    /// X at `y` (Java `XforY`).
    #[must_use]
    pub fn x_for_y(&self, y: f64) -> f64 {
        if y <= self.y0 {
            return self.x0;
        }
        if y >= self.y1 {
            return self.x1;
        }
        self.x_for_t(self.t_for_y(y))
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
        Self::t_for_y_coeffs(y, self.ycoeff0, self.ycoeff1, self.ycoeff2)
    }

    /// Parameter from coefficients (Java static
    /// `TforY(y, ycoeff0, ycoeff1, ycoeff2)`).
    #[must_use]
    pub fn t_for_y_coeffs(y: f64, mut ycoeff0: f64, ycoeff1: f64, ycoeff2: f64) -> f64 {
        ycoeff0 -= y;
        if ycoeff2 == 0.0 {
            let root = -ycoeff0 / ycoeff1;
            if (0.0..=1.0).contains(&root) {
                return root;
            }
        } else {
            let mut d = ycoeff1 * ycoeff1 - 4.0 * ycoeff2 * ycoeff0;
            if d >= 0.0 {
                d = d.sqrt();
                if ycoeff1 < 0.0 {
                    d = -d;
                }
                let q = (ycoeff1 + d) / -2.0;
                let root = q / ycoeff2;
                if (0.0..=1.0).contains(&root) {
                    return root;
                }
                if q != 0.0 {
                    let root2 = ycoeff0 / q;
                    if (0.0..=1.0).contains(&root2) {
                        return root2;
                    }
                }
            }
        }
        let y1v = ycoeff0 + ycoeff1 + ycoeff2;
        if 0.0 < f64::midpoint(ycoeff0, y1v) {
            0.0
        } else {
            1.0
        }
    }

    /// X at `t` (Java `XforT`).
    #[must_use]
    pub fn x_for_t(&self, t: f64) -> f64 {
        (self.xcoeff2 * t + self.xcoeff1) * t + self.xcoeff0
    }

    /// Y at `t` (Java `YforT`).
    #[must_use]
    pub fn y_for_t(&self, t: f64) -> f64 {
        (self.ycoeff2 * t + self.ycoeff1) * t + self.ycoeff0
    }

    /// X derivative (Java `dXforT`).
    #[must_use]
    pub fn dx_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => (self.xcoeff2 * t + self.xcoeff1) * t + self.xcoeff0,
            1 => 2.0 * self.xcoeff2 * t + self.xcoeff1,
            2 => 2.0 * self.xcoeff2,
            _ => 0.0,
        }
    }

    /// Y derivative (Java `dYforT`).
    #[must_use]
    pub fn dy_for_t(&self, t: f64, deriv: i32) -> f64 {
        match deriv {
            0 => (self.ycoeff2 * t + self.ycoeff1) * t + self.ycoeff0,
            1 => 2.0 * self.ycoeff2 * t + self.ycoeff1,
            2 => 2.0 * self.ycoeff2,
            _ => 0.0,
        }
    }

    /// Next vertical tangent parameter (Java
    /// `nextVertical`).
    #[must_use]
    pub fn next_vertical(&self, t0: f64, t1: f64) -> f64 {
        let t = -self.xcoeff1 / (2.0 * self.xcoeff2);
        if t > t0 && t < t1 { t } else { t1 }
    }

    /// Reversed curve (Java `getReversedCurve`).
    #[must_use]
    pub fn reversed(&self) -> Rc<Curve> {
        Rc::new(Curve::Order2(Order2Curve::new(
            self.x0,
            self.y0,
            self.cx0,
            self.cy0,
            self.x1,
            self.y1,
            -self.direction,
        )))
    }

    /// Sub-curve between Y bounds (Java
    /// `getSubCurve`; full-range identity handled
    /// by `Curve::sub_curve`).
    #[must_use]
    pub fn sub_curve(&self, ystart: f64, yend: f64, dir: i32) -> Rc<Curve> {
        let (t0, t1) = if ystart <= self.y0 {
            if yend >= self.y1 {
                return Rc::new(Curve::Order2(Order2Curve::new(
                    self.x0, self.y0, self.cx0, self.cy0, self.x1, self.y1, dir,
                )));
            }
            (
                0.0,
                Self::t_for_y_coeffs(yend, self.ycoeff0, self.ycoeff1, self.ycoeff2),
            )
        } else {
            let t1v = if yend >= self.y1 {
                1.0
            } else {
                Self::t_for_y_coeffs(yend, self.ycoeff0, self.ycoeff1, self.ycoeff2)
            };
            (
                Self::t_for_y_coeffs(ystart, self.ycoeff0, self.ycoeff1, self.ycoeff2),
                t1v,
            )
        };
        let mut eqn = [0.0_f64; 10];
        eqn[0] = self.x0;
        eqn[1] = self.y0;
        eqn[2] = self.cx0;
        eqn[3] = self.cy0;
        eqn[4] = self.x1;
        eqn[5] = self.y1;
        if t1 < 1.0 {
            Self::split(&mut eqn, 0, t1);
        }
        let i = if t0 <= 0.0 {
            0
        } else {
            Self::split(&mut eqn, 0, t0 / t1);
            4
        };
        Rc::new(Curve::Order2(Order2Curve::new(
            eqn[i],
            ystart,
            eqn[i + 2],
            eqn[i + 3],
            eqn[i + 4],
            yend,
            dir,
        )))
    }
}
