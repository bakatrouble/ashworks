// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Order3.insert`/`addInstance`/
//! `getHorizontalParams`/`split` statics split
//! from `order3.rs` (Java `Order3`).
#![expect(
    clippy::similar_names,
    reason = "exact comparison by design at these sites"
)]
#![expect(
    clippy::cast_sign_loss,
    reason = "exact comparison by design at these sites"
)]

use crate::flash::math::area::order3::Order3CurveArgs;
use std::rc::Rc;

use super::curve::{Curve, DECREASING};
use super::order3::Order3Curve;
use super::quadratic_equation::QuadraticEquation;

/// Arguments for [`add_instance`].
pub struct AddInstanceArgs<'a1> {
    pub curves: &'a1 mut Vec<Rc<Curve>>,
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub cx1: f64,
    pub cy1: f64,
    pub x1: f64,
    pub y1: f64,
    pub direction: i32,
}

/// Arguments for [`insert`].
pub struct InsertArgs<'a1> {
    pub curves: &'a1 mut Vec<Rc<Curve>>,
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub cx1: f64,
    pub cy1: f64,
    pub x1: f64,
    pub y1: f64,
    pub direction: i32,
}

impl Order3Curve {
    /// Inserts a cubic into `curves` (Java
    /// `Order3.insert` + `addInstance`).
    pub fn insert(args: InsertArgs<'_>) {
        let InsertArgs {
            curves,
            x0,
            y0,
            cx0,
            cy0,
            cx1,
            cy1,
            x1,
            y1,
            direction,
        } = args;
        let mut tmp = [0.0_f64; 24];
        let mut numparams = Self::get_horizontal_params(y0, cy0, cy1, y1, &mut tmp);
        if numparams == 0 {
            Self::add_instance(AddInstanceArgs {
                curves,
                x0,
                y0,
                cx0,
                cy0,
                cx1,
                cy1,
                x1,
                y1,
                direction,
            });
            return;
        }
        tmp[3] = x0;
        tmp[4] = y0;
        tmp[5] = cx0;
        tmp[6] = cy0;
        tmp[7] = cx1;
        tmp[8] = cy1;
        tmp[9] = x1;
        tmp[10] = y1;
        let mut t = tmp[0];
        if numparams > 1 && t > tmp[1] {
            tmp[0] = tmp[1];
            tmp[1] = t;
            t = tmp[0];
        }
        Self::split(&mut tmp, 3, t);
        if numparams > 1 {
            t = (tmp[1] - t) / (1.0 - t);
            Self::split(&mut tmp, 9, t);
        }
        let mut index: i32 = 3;
        if direction == DECREASING {
            index += numparams * 6;
        }
        while numparams >= 0 {
            #[expect(
                clippy::cast_sign_loss,
                reason = "index is non-negative by construction"
            )]
            let idx = index as usize;
            Self::add_instance(AddInstanceArgs {
                curves,
                x0: tmp[idx],
                y0: tmp[idx + 1],
                cx0: tmp[idx + 2],
                cy0: tmp[idx + 3],
                cx1: tmp[idx + 4],
                cy1: tmp[idx + 5],
                x1: tmp[idx + 6],
                y1: tmp[idx + 7],
                direction,
            });
            numparams -= 1;
            if direction == super::curve::INCREASING {
                index += 6;
            } else {
                index -= 6;
            }
        }
    }

    /// Adds one monotonic instance (Java
    /// `addInstance`).
    pub fn add_instance(args: AddInstanceArgs<'_>) {
        let AddInstanceArgs {
            curves,
            x0,
            y0,
            cx0,
            cy0,
            cx1,
            cy1,
            x1,
            y1,
            direction,
        } = args;
        if y0 > y1 {
            curves.push(Rc::new(Curve::Order3(Order3Curve::new(&Order3CurveArgs {
                x0: x1,
                y0: y1,
                cx0: cx1,
                cy0_in: cy1,
                cx1: cx0,
                cy1_in: cy0,
                x1: x0,
                y1: y0,
                direction: -direction,
            }))));
        } else if y1 > y0 {
            curves.push(Rc::new(Curve::Order3(Order3Curve::new(&Order3CurveArgs {
                x0,
                y0,
                cx0,
                cy0_in: cy0,
                cx1,
                cy1_in: cy1,
                x1,
                y1,
                direction,
            }))));
        }
    }

    /// Horizontal parameters (Java
    /// `getHorizontalParams`).
    #[must_use]
    pub fn get_horizontal_params(
        c0: f64,
        cp0_in: f64,
        cp1_in: f64,
        c1_in: f64,
        ret: &mut [f64],
    ) -> i32 {
        if c0 <= cp0_in && cp0_in <= cp1_in && cp1_in <= c1_in {
            return 0;
        }
        let mut c1 = c1_in;
        let mut cp1 = cp1_in;
        let mut cp0 = cp0_in;
        c1 -= cp1;
        cp1 -= cp0;
        cp0 -= c0;
        ret[0] = cp0;
        ret[1] = (cp1 - cp0) * 2.0;
        ret[2] = c1 - cp1 - cp1 + cp0;
        let mut eqn = [ret[0], ret[1], ret[2]];
        let mut res = [0.0_f64; 3];
        let numroots = QuadraticEquation::solve(&mut eqn, &mut res);
        let mut j = 0_i32;
        if numroots > 0 {
            for i in 0..numroots {
                let t = res[i as usize];
                if t > 0.0 && t < 1.0 {
                    ret[j as usize] = t;
                    j += 1;
                }
            }
        }
        j
    }

    /// Splits the cubic at `coords[pos..]`
    /// (Java `split`).
    pub fn split(coords: &mut [f64], pos: usize, t: f64) {
        coords[pos + 12] = coords[pos + 6];
        coords[pos + 13] = coords[pos + 7];
        let mut cx1 = coords[pos + 4];
        let mut cy1 = coords[pos + 5];
        let x1n = cx1 + (coords[pos + 12] - cx1) * t;
        let y1n = cy1 + (coords[pos + 13] - cy1) * t;
        let x0 = coords[pos];
        let y0 = coords[pos + 1];
        let cx0src = coords[pos + 2];
        let cy0src = coords[pos + 3];
        let x0n = x0 + (cx0src - x0) * t;
        let y0n = y0 + (cy0src - y0) * t;
        let cx0n = cx0src + (cx1 - cx0src) * t;
        let cy0n = cy0src + (cy1 - cy0src) * t;
        cx1 = cx0n + (x1n - cx0n) * t;
        cy1 = cy0n + (y1n - cy0n) * t;
        let cx0f = x0n + (cx0n - x0n) * t;
        let cy0f = y0n + (cy0n - y0n) * t;
        coords[pos + 2] = x0n;
        coords[pos + 3] = y0n;
        coords[pos + 4] = cx0f;
        coords[pos + 5] = cy0f;
        coords[pos + 6] = cx0f + (cx1 - cx0f) * t;
        coords[pos + 7] = cy0f + (cy1 - cy0f) * t;
        coords[pos + 8] = cx1;
        coords[pos + 9] = cy1;
        coords[pos + 10] = x1n;
        coords[pos + 11] = y1n;
    }
}
