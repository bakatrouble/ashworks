// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Order3.TforY`/`refine` split from
//! `cubic_curve.rs` (Java `Order3` cubic root
//! solving with memo cache).

use super::cubic_curve::Order3Curve;
use super::quadratic_curve::Order2Curve;
use crate::numconv::exact_eq;
use std::f64::consts::PI;

impl Order3Curve {
    /// Parameter at `y` (Java `TforY`, with the
    /// 3-entry memo cache).
    #[must_use]
    pub fn t_for_y(&self, vertical_pos: f64) -> f64 {
        if vertical_pos <= self.y0 {
            return 0.0;
        }
        if vertical_pos >= self.y1 {
            return 1.0;
        }
        if exact_eq(vertical_pos, self.yfort1.get()) {
            return self.tfory1.get();
        }
        if exact_eq(vertical_pos, self.yfort2.get()) {
            return self.tfory2.get();
        }
        if exact_eq(vertical_pos, self.yfort3.get()) {
            return self.tfory3.get();
        }
        let (_, ycoeff1, ycoeff2, ycoeff3) = self.ycoeffs();
        let ycoeff0 = self.ycoeff0_pub();
        if exact_eq(ycoeff3, 0.0) {
            return Order2Curve::t_for_y_coeffs(vertical_pos, ycoeff0, ycoeff1, ycoeff2);
        }
        let alpha = ycoeff2 / ycoeff3;
        let beta = ycoeff1 / ycoeff3;
        let gamma = (ycoeff0 - vertical_pos) / ycoeff3;
        let quad_val = (alpha * alpha - 3.0 * beta) / 9.0;
        let radius_val = (2.0 * alpha * alpha * alpha - 9.0 * alpha * beta + 27.0 * gamma) / 54.0;
        let r2 = radius_val * radius_val;
        let q3 = quad_val * quad_val * quad_val;
        let a_3 = alpha / 3.0;
        let mut time_param: f64;
        if r2 < q3 {
            let theta = (radius_val / q3.sqrt()).acos();
            let qn = -2.0 * quad_val.sqrt();
            time_param = self.refine(
                alpha,
                beta,
                gamma,
                vertical_pos,
                qn * (theta / 3.0).cos() - a_3,
            );
            if time_param < 0.0 {
                time_param = self.refine(
                    alpha,
                    beta,
                    gamma,
                    vertical_pos,
                    qn * ((theta + PI * 2.0) / 3.0).cos() - a_3,
                );
            }
            if time_param < 0.0 {
                time_param = self.refine(
                    alpha,
                    beta,
                    gamma,
                    vertical_pos,
                    qn * ((theta - PI * 2.0) / 3.0).cos() - a_3,
                );
            }
        } else {
            let mut rn = radius_val;
            let neg = rn < 0.0;
            let sum_val = (r2 - q3).sqrt();
            if neg {
                rn = -rn;
            }
            let mut big_a = (rn + sum_val).powf(1.0 / 3.0);
            if !neg {
                big_a = -big_a;
            }
            let big_b = if exact_eq(big_a, 0.0) {
                0.0
            } else {
                quad_val / big_a
            };
            time_param = self.refine(alpha, beta, gamma, vertical_pos, (big_a + big_b) - a_3);
        }
        if time_param < 0.0 {
            time_param = self.bisect_time_param(vertical_pos);
        }
        if time_param >= 0.0 {
            self.tfory3.set(self.tfory2.get());
            self.yfort3.set(self.yfort2.get());
            self.tfory2.set(self.tfory1.get());
            self.yfort2.set(self.yfort1.get());
            self.tfory1.set(time_param);
            self.yfort1.set(vertical_pos);
        }
        time_param
    }

    /// Bisection fallback for a negative time
    /// parameter (Java `TforY` tail).
    fn bisect_time_param(&self, vertical_pos: f64) -> f64 {
        let mut t0 = 0.0;
        let mut t1 = 1.0;
        loop {
            let time_param = f64::midpoint(t0, t1);
            if exact_eq(time_param, t0) || exact_eq(time_param, t1) {
                return time_param;
            }
            let yt = self.y_for_t(time_param);
            if yt < vertical_pos {
                t0 = time_param;
            } else if yt > vertical_pos {
                t1 = time_param;
            } else {
                return time_param;
            }
        }
    }

    /// ycoeff0 accessor for the degenerate case
    /// (Java package field).
    #[must_use]
    pub const fn ycoeff0_pub(&self) -> f64 {
        self.ycoeffs().0
    }

    /// Newton/bisection refinement (Java
    /// `refine`; verbose debug block dropped).
    #[must_use]
    pub fn refine(&self, _a: f64, _b: f64, _c: f64, target: f64, t_in: f64) -> f64 {
        if t_in < -0.1 || t_in > 1.1 {
            return -1.0;
        }
        let mut time_param = t_in;
        let mut vertical_pos = self.y_for_t(time_param);
        let (mut t0, mut t1) = if vertical_pos < target {
            (time_param, 1.0)
        } else {
            (0.0, time_param)
        };
        let mut useslope = true;
        while !exact_eq(vertical_pos, target) {
            if useslope {
                let slope = self.dy_for_t(time_param, 1);
                if exact_eq(slope, 0.0) {
                    useslope = false;
                    continue;
                }
                let t2 = time_param + (target - vertical_pos) / slope;
                if exact_eq(t2, time_param) || t2 <= t0 || t2 >= t1 {
                    useslope = false;
                    continue;
                }
                time_param = t2;
            } else {
                let t2 = f64::midpoint(t0, t1);
                if exact_eq(t2, t0) || exact_eq(t2, t1) {
                    break;
                }
                time_param = t2;
            }
            vertical_pos = self.y_for_t(time_param);
            if vertical_pos < target {
                t0 = time_param;
            } else if vertical_pos > target {
                t1 = time_param;
            } else {
                break;
            }
        }
        if time_param > 1.0 { -1.0 } else { time_param }
    }

    /// X at `y` (Java `XforY`).
    #[must_use]
    pub fn x_for_y(&self, vertical_pos: f64) -> f64 {
        if vertical_pos <= self.y0 {
            return self.x0;
        }
        if vertical_pos >= self.y1 {
            return self.x1;
        }
        self.x_for_t(self.t_for_y(vertical_pos))
    }
}
