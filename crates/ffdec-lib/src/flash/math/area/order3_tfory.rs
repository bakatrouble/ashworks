// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Order3.TforY`/`refine` split from
//! `order3.rs` (Java `Order3` cubic root
//! solving with memo cache).
#![expect(
    clippy::float_cmp,
    reason = "Java source preserved verbatim in this port"
)]
#![expect(
    clippy::many_single_char_names,
    reason = "Java source preserved verbatim in this port"
)]

use super::order2::Order2Curve;
use super::order3::Order3Curve;

impl Order3Curve {
    /// Parameter at `y` (Java `TforY`, with the
    /// 3-entry memo cache).
    #[must_use]
    pub fn t_for_y(&self, y: f64) -> f64 {
        if y <= self.y0 {
            return 0.0;
        }
        if y >= self.y1 {
            return 1.0;
        }
        if y == self.yfort1.get() {
            return self.tfory1.get();
        }
        if y == self.yfort2.get() {
            return self.tfory2.get();
        }
        if y == self.yfort3.get() {
            return self.tfory3.get();
        }
        let (_, ycoeff1, ycoeff2, ycoeff3) = self.ycoeffs();
        let ycoeff0 = self.ycoeff0_pub();
        if ycoeff3 == 0.0 {
            return Order2Curve::t_for_y_coeffs(y, ycoeff0, ycoeff1, ycoeff2);
        }
        let a = ycoeff2 / ycoeff3;
        let b = ycoeff1 / ycoeff3;
        let c = (ycoeff0 - y) / ycoeff3;
        let q = (a * a - 3.0 * b) / 9.0;
        let r = (2.0 * a * a * a - 9.0 * a * b + 27.0 * c) / 54.0;
        let r2 = r * r;
        let q3 = q * q * q;
        let a_3 = a / 3.0;
        let mut t: f64;
        if r2 < q3 {
            let theta = (r / q3.sqrt()).acos();
            let qn = -2.0 * q.sqrt();
            t = self.refine(a, b, c, y, qn * (theta / 3.0).cos() - a_3);
            if t < 0.0 {
                t = self.refine(
                    a,
                    b,
                    c,
                    y,
                    qn * ((theta + std::f64::consts::PI * 2.0) / 3.0).cos() - a_3,
                );
            }
            if t < 0.0 {
                t = self.refine(
                    a,
                    b,
                    c,
                    y,
                    qn * ((theta - std::f64::consts::PI * 2.0) / 3.0).cos() - a_3,
                );
            }
        } else {
            let mut rn = r;
            let neg = rn < 0.0;
            let s = (r2 - q3).sqrt();
            if neg {
                rn = -rn;
            }
            let mut big_a = (rn + s).powf(1.0 / 3.0);
            if !neg {
                big_a = -big_a;
            }
            let big_b = if big_a == 0.0 { 0.0 } else { q / big_a };
            t = self.refine(a, b, c, y, (big_a + big_b) - a_3);
        }
        if t < 0.0 {
            let mut t0 = 0.0;
            let mut t1 = 1.0;
            loop {
                t = f64::midpoint(t0, t1);
                if t == t0 || t == t1 {
                    break;
                }
                let yt = self.y_for_t(t);
                if yt < y {
                    t0 = t;
                } else if yt > y {
                    t1 = t;
                } else {
                    break;
                }
            }
        }
        if t >= 0.0 {
            self.tfory3.set(self.tfory2.get());
            self.yfort3.set(self.yfort2.get());
            self.tfory2.set(self.tfory1.get());
            self.yfort2.set(self.yfort1.get());
            self.tfory1.set(t);
            self.yfort1.set(y);
        }
        t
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
        let mut t = t_in;
        let mut y = self.y_for_t(t);
        let (mut t0, mut t1) = if y < target { (t, 1.0) } else { (0.0, t) };
        let mut useslope = true;
        while y != target {
            if useslope {
                let slope = self.dy_for_t(t, 1);
                if slope == 0.0 {
                    useslope = false;
                    continue;
                }
                let t2 = t + (target - y) / slope;
                if t2 == t || t2 <= t0 || t2 >= t1 {
                    useslope = false;
                    continue;
                }
                t = t2;
            } else {
                let t2 = f64::midpoint(t0, t1);
                if t2 == t0 || t2 == t1 {
                    break;
                }
                t = t2;
            }
            y = self.y_for_t(t);
            if y < target {
                t0 = t;
            } else if y > target {
                t1 = t;
            } else {
                break;
            }
        }
        if t > 1.0 { -1.0 } else { t }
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
}
