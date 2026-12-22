// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second-quadrant and t-split checks of
//! `curve_find_intersect::Curve::find_intersect`
//! (split for the layout limit).

#![expect(
    clippy::float_cmp,
    reason = "intersection parts test parameters against copied segment endpoints for exact identity at the join"
)]

use super::curve::Curve;
use super::curve_find_intersect::FindIntersectArgs;

impl Curve {
    /// Last two quadrant checks of the both-split
    /// branch of [`Self::find_intersect`].
    pub(super) fn intersect_quadrants_b(
        &self,
        args: &mut FindIntersectArgs<'_, '_>,
        s_mid: (f64, f64, f64),
        t_mid: (f64, f64, f64),
    ) -> bool {
        let (s, xs, ys) = s_mid;
        let (t, xt, yt) = t_mid;
        let (that, ymin, slevel, tlevel, _s0, _xs0, _ys0, s1, xs1, ys1, t0, xt0, yt0, t1, xt1, yt1) = (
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
        false
    }

    /// T-split-only branch of [`Self::find_intersect`].
    pub(super) fn intersect_t_split(&self, args: &mut FindIntersectArgs<'_, '_>) -> bool {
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
        false
    }
}
