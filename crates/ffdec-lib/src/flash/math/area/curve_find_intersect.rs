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

/// Arguments for [`find_intersect`].
pub struct FindIntersectArgs<'a1, 'a2> {
    pub that: &'a1 Curve,
    pub yrange: &'a2 mut [f64; 2],
    pub ymin: f64,
    pub slevel: i32,
    pub tlevel: i32,
    pub s0: f64,
    pub xs0: f64,
    pub ys0: f64,
    pub s1: f64,
    pub xs1: f64,
    pub ys1: f64,
    pub t0: f64,
    pub xt0: f64,
    pub yt0: f64,
    pub t1: f64,
    pub xt1: f64,
    pub yt1: f64,
}

impl Curve {
    /// Subdivision intersection search (Java
    /// `findIntersect`); no-progress stalls return
    /// false (see module deviation note).
    #[expect(
        clippy::too_many_lines,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub fn find_intersect(&self, args: FindIntersectArgs<'_, '_>) -> bool {
        let FindIntersectArgs {
            that,
            yrange,
            ymin,
            slevel,
            tlevel,
            s0,
            xs0,
            ys0,
            s1,
            xs1,
            ys1,
            t0,
            xt0,
            yt0,
            t1,
            xt1,
            yt1,
        } = args;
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
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel: tlevel + 1,
                        s0,
                        xs0,
                        ys0,
                        s1: s,
                        xs1: xs,
                        ys1: ys,
                        t0,
                        xt0,
                        yt0,
                        t1: t,
                        xt1: xt,
                        yt1: yt,
                    })
                {
                    return true;
                }
                if ys >= yt
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel: tlevel + 1,
                        s0,
                        xs0,
                        ys0,
                        s1: s,
                        xs1: xs,
                        ys1: ys,
                        t0: t,
                        xt0: xt,
                        yt0: yt,
                        t1,
                        xt1,
                        yt1,
                    })
                {
                    return true;
                }
                if yt >= ys
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel: tlevel + 1,
                        s0: s,
                        xs0: xs,
                        ys0: ys,
                        s1,
                        xs1,
                        ys1,
                        t0,
                        xt0,
                        yt0,
                        t1: t,
                        xt1: xt,
                        yt1: yt,
                    })
                {
                    return true;
                }
                if ys1 >= yt
                    && yt1 >= ys
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel: tlevel + 1,
                        s0: s,
                        xs0: xs,
                        ys0: ys,
                        s1,
                        xs1,
                        ys1,
                        t0: t,
                        xt0: xt,
                        yt0: yt,
                        t1,
                        xt1,
                        yt1,
                    })
                {
                    return true;
                }
            } else {
                if ys >= yt0
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel,
                        s0,
                        xs0,
                        ys0,
                        s1: s,
                        xs1: xs,
                        ys1: ys,
                        t0,
                        xt0,
                        yt0,
                        t1,
                        xt1,
                        yt1,
                    })
                {
                    return true;
                }
                if yt1 >= ys
                    && self.find_intersect(FindIntersectArgs {
                        that,
                        yrange,
                        ymin,
                        slevel: slevel + 1,
                        tlevel,
                        s0: s,
                        xs0: xs,
                        ys0: ys,
                        s1,
                        xs1,
                        ys1,
                        t0,
                        xt0,
                        yt0,
                        t1,
                        xt1,
                        yt1,
                    })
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
                && self.find_intersect(FindIntersectArgs {
                    that,
                    yrange,
                    ymin,
                    slevel,
                    tlevel: tlevel + 1,
                    s0,
                    xs0,
                    ys0,
                    s1,
                    xs1,
                    ys1,
                    t0,
                    xt0,
                    yt0,
                    t1: t,
                    xt1: xt,
                    yt1: yt,
                })
            {
                return true;
            }
            if ys1 >= yt
                && self.find_intersect(FindIntersectArgs {
                    that,
                    yrange,
                    ymin,
                    slevel,
                    tlevel: tlevel + 1,
                    s0,
                    xs0,
                    ys0,
                    s1,
                    xs1,
                    ys1,
                    t0: t,
                    xt0: xt,
                    yt0: yt,
                    t1,
                    xt1,
                    yt1,
                })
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
