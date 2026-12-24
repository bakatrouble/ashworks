// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generic `Curve.compareTo` + `findIntersect`
//! split from `curve.rs` (Java `Curve`).
//!
//! Deviations: Java `InternalError` throws from
//! the generic comparison become panics with the
//! same messages, except the caught
//! `findIntersect` failures inside `compareTo`
//! (Java catches `Throwable`, prints, returns 0;
//! the port returns false from the subdivision
//! and 0 from the comparison). Debug prints
//! dropped.

use super::curve::Curve;
use crate::math::area::curve_find_intersect::FindIntersectState;
use crate::numconv::exact_eq;

/// Setup results of `compare_to_generic`.
struct ComparePhaseResult {
    y0: f64,
    y1: f64,
    s0: f64,
    ys0: f64,
    s1: f64,
    t0: f64,
    yt0: f64,
    t1: f64,
    xs0: f64,
    xt0: f64,
    ymin: f64,
}

impl Curve {
    /// Ordering sign (Java `orderof`).
    #[must_use]
    pub fn order_of(x1: f64, x2: f64) -> i32 {
        match x1.total_cmp(&x2) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => 0,
        }
    }

    /// Signed bit difference (Java
    /// `signeddiffbits`).
    #[must_use]
    pub fn signed_diff_bits(y1: f64, y2: f64) -> i64 {
        y1.to_bits()
            .cast_signed()
            .wrapping_sub(y2.to_bits().cast_signed())
    }

    /// Absolute bit difference (Java `diffbits`).
    #[must_use]
    pub fn diff_bits(y1: f64, y2: f64) -> i64 {
        y1.to_bits()
            .cast_signed()
            .wrapping_sub(y2.to_bits().cast_signed())
            .abs()
    }

    /// Previous representable double (Java
    /// `prev`).
    #[must_use]
    pub fn prev(v: f64) -> f64 {
        f64::from_bits(v.to_bits().wrapping_sub(1))
    }

    /// Next representable double (Java `next`).
    #[must_use]
    pub fn next(v: f64) -> f64 {
        f64::from_bits(v.to_bits().wrapping_add(1))
    }

    /// Refines `t` so `YforT(t)` reaches `y0`
    /// (Java `refineTforY`).
    #[must_use]
    pub fn refine_t_for_y(&self, t0_in: f64, yt0_in: f64, y0: f64) -> f64 {
        let (mut t0, mut yt0) = (t0_in, yt0_in);
        let mut t1 = 1.0;
        loop {
            let th = f64::midpoint(t0, t1);
            if exact_eq(th, t0) || exact_eq(th, t1) {
                return t1;
            }
            let y = self.y_for_t(th);
            if y < y0 {
                t0 = th;
                yt0 = y;
            } else if y > y0 {
                t1 = th;
            } else {
                return t1;
            }
            let _ = yt0;
        }
    }

    /// Relative closeness (Java `fairlyClose`).
    #[must_use]
    pub fn fairly_close(&self, v1: f64, v2: f64) -> bool {
        (v1 - v2).abs() < v1.abs().max(v2.abs()) * 1e-8
    }

    /// Curve ordering (Java `Curve.compareTo`
    /// generic + `Order1` fast path).
    pub fn compare_to(&self, that: &Curve, yrange: &mut [f64; 2]) -> i32 {
        if let (Curve::Order1(c1), Curve::Order1(c2)) = (self, that) {
            return c1.compare_to_line(c2, yrange);
        }
        self.compare_to_generic(that, yrange)
    }

    /// Setup phase of [`Self::compare_to_generic`]:
    /// y-clamp, x-range early exits, and t-refinement.
    fn compare_setup(
        &self,
        that: &Curve,
        yrange: &mut [f64; 2],
    ) -> Result<ComparePhaseResult, i32> {
        let y0 = yrange[0];
        let y1 = yrange[1].min(self.get_y_bot()).min(that.get_y_bot());
        if y1.partial_cmp(&yrange[0]) != Some(std::cmp::Ordering::Greater) {
            return Err(0);
        }
        yrange[1] = y1;
        if self.get_x_max() <= that.get_x_min() {
            if exact_eq(self.get_x_min(), that.get_x_max()) {
                return Err(0);
            }
            return Err(-1);
        }
        if self.get_x_min() >= that.get_x_max() {
            return Err(1);
        }
        let mut s0 = self.t_for_y(y0);
        let mut ys0 = self.y_for_t(s0);
        if ys0 < y0 {
            s0 = self.refine_t_for_y(s0, ys0, y0);
            ys0 = self.y_for_t(s0);
        }
        let mut s1 = self.t_for_y(y1);
        if self.y_for_t(s1) < y0 {
            s1 = self.refine_t_for_y(s1, self.y_for_t(s1), y0);
        }
        let mut t0 = that.t_for_y(y0);
        let mut yt0 = that.y_for_t(t0);
        if yt0 < y0 {
            t0 = that.refine_t_for_y(t0, yt0, y0);
            yt0 = that.y_for_t(t0);
        }
        let mut t1 = that.t_for_y(y1);
        if that.y_for_t(t1) < y0 {
            t1 = that.refine_t_for_y(t1, that.y_for_t(t1), y0);
        }
        let xs0 = self.x_for_t(s0);
        let xt0 = that.x_for_t(t0);
        let scale = y0.abs().max(y1.abs());
        let ymin = (scale * 1e-14).max(1e-300);
        Ok(ComparePhaseResult {
            y0,
            y1,
            s0,
            ys0,
            s1,
            t0,
            yt0,
            t1,
            xs0,
            xt0,
            ymin,
        })
    }

    /// Bump-search phase of [`Self::compare_to_generic`]:
    /// when the start points are fairly close, probes
    /// nearby y values for a close pair.
    fn bump_search_close(
        &self,
        that: &Curve,
        yrange: &mut [f64; 2],
        setup: &ComparePhaseResult,
    ) -> bool {
        let (y0, y1, xs0, xt0, ymin) = (setup.y0, setup.y1, setup.xs0, setup.xt0, setup.ymin);
        if !self.fairly_close(xs0, xt0) {
            return false;
        }
        let mut bump = ymin;
        let maxbump = (ymin * 1e13).min((y1 - y0) * 0.1);
        let mut y = y0 + bump;
        if !y1.is_finite() {
            return true;
        }
        while y <= y1 {
            if self.fairly_close(self.x_for_y(y), that.x_for_y(y)) {
                bump *= 2.0;
                if bump > maxbump {
                    bump = maxbump;
                }
            } else {
                y -= bump;
                loop {
                    bump /= 2.0;
                    let newy = y + bump;
                    if newy <= y {
                        break;
                    }
                    if self.fairly_close(self.x_for_y(newy), that.x_for_y(newy)) {
                        y = newy;
                    }
                }
                break;
            }
            y += bump;
        }
        if y > y0 {
            if y < y1 {
                yrange[1] = y;
            }
            return true;
        }
        false
    }

    fn compare_to_generic(&self, that: &Curve, yrange: &mut [f64; 2]) -> i32 {
        let setup = match self.compare_setup(that, yrange) {
            Ok(setup) => setup,
            Err(code) => return code,
        };
        if self.bump_search_close(that, yrange, &setup) {
            return 0;
        }
        let ComparePhaseResult {
            y0: _,
            y1: _,
            mut s0,
            mut ys0,
            s1,
            mut t0,
            mut yt0,
            t1,
            mut xs0,
            mut xt0,
            ymin,
        } = setup;
        while s0 < s1 && t0 < t1 {
            let sh = self.next_vertical(s0, s1);
            let xsh = self.x_for_t(sh);
            let ysh = self.y_for_t(sh);
            let th = that.next_vertical(t0, t1);
            let xth = that.x_for_t(th);
            let yth = that.y_for_t(th);
            if self.find_intersect(FindIntersectState {
                that,
                yrange,
                ymin,
                slevel: 0,
                tlevel: 0,
                s0,
                xs0,
                ys0,
                s1: sh,
                xs1: xsh,
                ys1: ysh,
                t0,
                xt0,
                yt0,
                t1: th,
                xt1: xth,
                yt1: yth,
            }) {
                break;
            }
            if ysh < yth {
                if ysh > yrange[0] {
                    if ysh < yrange[1] {
                        yrange[1] = ysh;
                    }
                    break;
                }
                s0 = sh;
                xs0 = xsh;
                ys0 = ysh;
            } else {
                if yth > yrange[0] {
                    if yth < yrange[1] {
                        yrange[1] = yth;
                    }
                    break;
                }
                t0 = th;
                xt0 = xth;
                yt0 = yth;
            }
        }
        let y_mid = f64::midpoint(yrange[0], yrange[1]);
        Self::order_of(self.x_for_y(y_mid), that.x_for_y(y_mid))
    }
}
