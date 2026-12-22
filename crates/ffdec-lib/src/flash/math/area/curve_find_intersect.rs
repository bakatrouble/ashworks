// SPDX-License-Identifier: LGPL-3.0-or-later
//! `findIntersect` split from `curve_compare.rs`
//! (Java `Curve.findIntersect`).

#![expect(
    clippy::float_cmp,
    reason = "intersection search tests parameters against copied segment endpoints and the exactly-zero determinant"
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
    pub fn find_intersect(&self, args: FindIntersectArgs<'_, '_>) -> bool {
        let mut args = args;
        let _ = (args.slevel, args.tlevel, args.ymin);
        if args.ys0 > args.yt1 || args.yt0 > args.ys1 {
            return false;
        }
        if args.xs0.min(args.xs1) > args.xt0.max(args.xt1)
            || args.xs0.max(args.xs1) < args.xt0.min(args.xt1)
        {
            return false;
        }
        if args.s1 - args.s0 > TMIN {
            let s = f64::midpoint(args.s0, args.s1);
            let xs = self.x_for_t(s);
            let ys = self.y_for_t(s);
            if s == args.s0 || s == args.s1 {
                return false;
            }
            if args.t1 - args.t0 > TMIN {
                let t = f64::midpoint(args.t0, args.t1);
                let xt = args.that.x_for_t(t);
                let yt = args.that.y_for_t(t);
                if t == args.t0 || t == args.t1 {
                    return false;
                }
                if self.intersect_quadrants_a(&mut args, (s, xs, ys), (t, xt, yt)) {
                    return true;
                }
                return self.intersect_quadrants_b(&mut args, (s, xs, ys), (t, xt, yt));
            }
            return self.intersect_s_split(&mut args, (s, xs, ys));
        } else if args.t1 - args.t0 > TMIN {
            return self.intersect_t_split(&mut args);
        }
        let xlk = args.xs1 - args.xs0;
        let ylk = args.ys1 - args.ys0;
        let xnm = args.xt1 - args.xt0;
        let ynm = args.yt1 - args.yt0;
        let xmk = args.xt0 - args.xs0;
        let ymk = args.yt0 - args.ys0;
        let det = xnm * ylk - ynm * xlk;
        if det != 0.0 {
            let detinv = 1.0 / det;
            let s_par = (xnm * ymk - ynm * xmk) * detinv;
            let t_par = (xlk * ymk - ylk * xmk) * detinv;
            if (0.0..=1.0).contains(&s_par) && (0.0..=1.0).contains(&t_par) {
                let s = args.s0 + s_par * (args.s1 - args.s0);
                let t = args.t0 + t_par * (args.t1 - args.t0);
                let y = f64::midpoint(self.y_for_t(s), args.that.y_for_t(t));
                if y <= args.yrange[1] && y > args.yrange[0] {
                    args.yrange[1] = y;
                    return true;
                }
            }
        }
        false
    }

    /// First two quadrant checks of the both-split
    /// branch of [`Self::find_intersect`].
    fn intersect_quadrants_a(
        &self,
        args: &mut FindIntersectArgs<'_, '_>,
        s_mid: (f64, f64, f64),
        t_mid: (f64, f64, f64),
    ) -> bool {
        let (s, xs, ys) = s_mid;
        let (t, xt, yt) = t_mid;
        let (that, ymin, slevel, tlevel, s0, xs0, ys0, _s1, _xs1, _ys1, t0, xt0, yt0, t1, xt1, yt1) = (
            args.that,
            args.ymin,
            args.slevel,
            args.tlevel,
            args.s0,
            args.xs0,
            args.ys0,
            args.s1,
            args.xs1,
            args.ys1,
            args.t0,
            args.xt0,
            args.yt0,
            args.t1,
            args.xt1,
            args.yt1,
        );
        let yrange = &mut *args.yrange;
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
        false
    }

    /// S-split-only checks of [`Self::find_intersect`].
    fn intersect_s_split(
        &self,
        args: &mut FindIntersectArgs<'_, '_>,
        s_mid: (f64, f64, f64),
    ) -> bool {
        let (s, xs, ys) = s_mid;
        let (that, ymin, slevel, tlevel, s0, xs0, ys0, s1, xs1, ys1, t0, xt0, yt0, t1, xt1, yt1) = (
            args.that,
            args.ymin,
            args.slevel,
            args.tlevel,
            args.s0,
            args.xs0,
            args.ys0,
            args.s1,
            args.xs1,
            args.ys1,
            args.t0,
            args.xt0,
            args.yt0,
            args.t1,
            args.xt1,
            args.yt1,
        );
        let yrange = &mut *args.yrange;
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
        false
    }
}
