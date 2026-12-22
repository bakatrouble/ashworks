// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Curve.insert*` statics split from
//! `curve.rs` (Java `Curve` insertion helpers).
#![expect(
    clippy::float_cmp,
    reason = "exact comparison by design at these sites"
)]

use crate::flash::math::area::order2::Order2InsertArgs;
use crate::flash::math::area::order3_insert::InsertArgs;
use std::rc::Rc;

use super::curve::{Curve, DECREASING, INCREASING};
use super::order0::Order0Curve;
use super::order1::Order1Curve;
use super::order2::Order2Curve;
use super::order3::Order3Curve;

impl Curve {
    /// Inserts a moveto point (Java `insertMove`).
    pub fn insert_move(curves: &mut Vec<Rc<Curve>>, x: f64, y: f64) {
        curves.push(Rc::new(Curve::Order0(Order0Curve::new(x, y))));
    }

    /// Inserts a line, skipping horizontals
    /// (Java `insertLine`).
    pub fn insert_line(curves: &mut Vec<Rc<Curve>>, x0: f64, y0: f64, x1: f64, y1: f64) {
        if y0 < y1 {
            curves.push(Rc::new(Curve::Order1(Order1Curve::new(
                x0, y0, x1, y1, INCREASING,
            ))));
        } else if y0 > y1 {
            curves.push(Rc::new(Curve::Order1(Order1Curve::new(
                x1, y1, x0, y0, DECREASING,
            ))));
        }
    }

    /// Inserts a quadratic (Java `insertQuad`;
    /// `coords` is `[cx, cy, x1, y1, ...]`).
    pub fn insert_quad(curves: &mut Vec<Rc<Curve>>, x0: f64, y0: f64, coords: &[f64]) {
        let y1 = coords[3];
        if y0 > y1 {
            Order2Curve::insert(Order2InsertArgs {
                curves,
                coords_in: coords,
                x0: coords[2],
                y0: y1,
                cx0: coords[0],
                cy0: coords[1],
                x1: x0,
                y1: y0,
                direction: DECREASING,
            });
        } else if y0 == y1 && y0 == coords[1] {
            // Do not add horizontal lines.
        } else {
            Order2Curve::insert(Order2InsertArgs {
                curves,
                coords_in: coords,
                x0,
                y0,
                cx0: coords[0],
                cy0: coords[1],
                x1: coords[2],
                y1,
                direction: INCREASING,
            });
        }
    }

    /// Inserts a cubic (Java `insertCubic`;
    /// `coords` is `[cx0, cy0, cx1, cy1, x1, y1]`).
    pub fn insert_cubic(curves: &mut Vec<Rc<Curve>>, x0: f64, y0: f64, coords: &[f64]) {
        let y1 = coords[5];
        if y0 > y1 {
            Order3Curve::insert(InsertArgs {
                curves,
                x0: coords[4],
                y0: y1,
                cx0: coords[2],
                cy0: coords[3],
                cx1: coords[0],
                cy1: coords[1],
                x1: x0,
                y1: y0,
                direction: DECREASING,
            });
        } else if y0 == y1 && y0 == coords[1] && y0 == coords[3] {
            // Do not add horizontal lines.
        } else {
            Order3Curve::insert(InsertArgs {
                curves,
                x0,
                y0,
                cx0: coords[0],
                cy0: coords[1],
                cx1: coords[2],
                cy1: coords[3],
                x1: coords[4],
                y1,
                direction: INCREASING,
            });
        }
    }
}
