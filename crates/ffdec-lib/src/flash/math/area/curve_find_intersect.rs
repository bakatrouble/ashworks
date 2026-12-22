// SPDX-License-Identifier: LGPL-3.0-or-later
//! `findIntersect` split from `curve_compare.rs`
//! (Java `Curve.findIntersect`).

#![expect(
    clippy::float_cmp,
    reason = "values at these sites are exact doubles; comparison is by exact value"
)]

use super::curve::Curve;

/// Minimum subdivision span (Java `TMIN`).
pub const TMIN: f64 = 1e-3;

impl Curve {
    /// Subdivision intersection search (Java
    /// `findIntersect`); no-progress stalls return
    /// false (see module deviation note).
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub fn find_intersect(
        &self,
        that: &Curve,
        yrange: &mut [f64; 2],
        ymin: f64,
        slevel: i32,
        tlevel: i32,
        s0: f64,
        xs0: f64,
        ys0: f64,
        s1: f64,
        xs1: f64,
        ys1: f64,
        t0: f64,
        xt0: f64,
        yt0: f64,
        t1: f64,
        xt1: f64,
        yt1: f64,
    ) -> bool {
        let _ = (slevel, tlevel, ymin);
        if ys0 > yt1 || yt0 > ys1 {
            return false;
        }
        if xs0.min(xs1) > xt0.max(xt1) || xs0.max(xs1) < xt0.min(xt1) {
            return false;
        }
        if s1 - s0 > TMIN {
            let s = f64::midpoint(s0, s1);
            let xs = self.x_for_t(s);
            let ys = self.y_for_t(s);
            if s == s0 || s == s1 {
                return false;
            }
            if t1 - t0 > TMIN {
                let t = f64::midpoint(t0, t1);
                let xt = that.x_for_t(t);
                let yt = that.y_for_t(t);
                if t == t0 || t == t1 {
                    return false;
                }
                if ys >= yt0
                    && yt >= ys0
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel + 1,
                        s0,
                        xs0,
                        ys0,
                        s,
                        xs,
                        ys,
                        t0,
                        xt0,
                        yt0,
                        t,
                        xt,
                        yt,
                    )
                {
                    return true;
                }
                if ys >= yt
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel + 1,
                        s0,
                        xs0,
                        ys0,
                        s,
                        xs,
                        ys,
                        t,
                        xt,
                        yt,
                        t1,
                        xt1,
                        yt1,
                    )
                {
                    return true;
                }
                if yt >= ys
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel + 1,
                        s,
                        xs,
                        ys,
                        s1,
                        xs1,
                        ys1,
                        t0,
                        xt0,
                        yt0,
                        t,
                        xt,
                        yt,
                    )
                {
                    return true;
                }
                if ys1 >= yt
                    && yt1 >= ys
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel + 1,
                        s,
                        xs,
                        ys,
                        s1,
                        xs1,
                        ys1,
                        t,
                        xt,
                        yt,
                        t1,
                        xt1,
                        yt1,
                    )
                {
                    return true;
                }
            } else {
                if ys >= yt0
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel,
                        s0,
                        xs0,
                        ys0,
                        s,
                        xs,
                        ys,
                        t0,
                        xt0,
                        yt0,
                        t1,
                        xt1,
                        yt1,
                    )
                {
                    return true;
                }
                if yt1 >= ys
                    && self.find_intersect(
                        that,
                        yrange,
                        ymin,
                        slevel + 1,
                        tlevel,
                        s,
                        xs,
                        ys,
                        s1,
                        xs1,
                        ys1,
                        t0,
                        xt0,
                        yt0,
                        t1,
                        xt1,
                        yt1,
                    )
                {
                    return true;
                }
            }
        } else if t1 - t0 > TMIN {
            let t = f64::midpoint(t0, t1);
            let xt = that.x_for_t(t);
            let yt = that.y_for_t(t);
            if t == t0 || t == t1 {
                return false;
            }
            if yt >= ys0
                && self.find_intersect(
                    that,
                    yrange,
                    ymin,
                    slevel,
                    tlevel + 1,
                    s0,
                    xs0,
                    ys0,
                    s1,
                    xs1,
                    ys1,
                    t0,
                    xt0,
                    yt0,
                    t,
                    xt,
                    yt,
                )
            {
                return true;
            }
            if ys1 >= yt
                && self.find_intersect(
                    that,
                    yrange,
                    ymin,
                    slevel,
                    tlevel + 1,
                    s0,
                    xs0,
                    ys0,
                    s1,
                    xs1,
                    ys1,
                    t,
                    xt,
                    yt,
                    t1,
                    xt1,
                    yt1,
                )
            {
                return true;
            }
        } else {
            let xlk = xs1 - xs0;
            let ylk = ys1 - ys0;
            let xnm = xt1 - xt0;
            let ynm = yt1 - yt0;
            let xmk = xt0 - xs0;
            let ymk = yt0 - ys0;
            let det = xnm * ylk - ynm * xlk;
            if det != 0.0 {
                let detinv = 1.0 / det;
                let s_par = (xnm * ymk - ynm * xmk) * detinv;
                let t_par = (xlk * ymk - ylk * xmk) * detinv;
                if (0.0..=1.0).contains(&s_par) && (0.0..=1.0).contains(&t_par) {
                    let s = s0 + s_par * (s1 - s0);
                    let t = t0 + t_par * (t1 - t0);
                    let y = f64::midpoint(self.y_for_t(s), that.y_for_t(t));
                    if y <= yrange[1] && y > yrange[0] {
                        yrange[1] = y;
                        return true;
                    }
                }
            }
        }
        false
    }
}
