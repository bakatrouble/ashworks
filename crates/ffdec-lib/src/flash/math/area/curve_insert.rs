// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Curve.insert*` statics split from
//! `curve.rs` (Java `Curve` insertion helpers).

use crate::flash::math::area::cubic_insert::InsertInputs;
use crate::flash::math::area::quadratic_curve::Order2InsertInputs;
use crate::flash::math::point2d::Point2d;
use std::rc::Rc;

use super::cubic_curve::Order3Curve;
use super::curve::{Curve, DECREASING, INCREASING};
use super::line_curve::Order1Curve;
use super::point_curve::Order0Curve;
use super::quadratic_curve::Order2Curve;
use crate::numconv::exact_eq;

impl Curve {
    /// Inserts a moveto point (Java `insertMove`).
    pub fn insert_move(curves: &mut Vec<Rc<Curve>>, point: Point2d) {
        curves.push(Rc::new(Curve::Order0(Order0Curve::new(point.x, point.y))));
    }

    /// Inserts a line, skipping horizontals
    /// (Java `insertLine`).
    pub fn insert_line(curves: &mut Vec<Rc<Curve>>, from: Point2d, to: Point2d) {
        if from.y < to.y {
            curves.push(Rc::new(Curve::Order1(Order1Curve::new(
                from.x, from.y, to.x, to.y, INCREASING,
            ))));
        } else if from.y > to.y {
            curves.push(Rc::new(Curve::Order1(Order1Curve::new(
                to.x, to.y, from.x, from.y, DECREASING,
            ))));
        }
    }

    /// Inserts a quadratic (Java `insertQuad`;
    /// `coords` is `[cx, cy, x1, y1, ...]`).
    pub fn insert_quad(curves: &mut Vec<Rc<Curve>>, start: Point2d, coords: &[f64]) {
        let y1 = coords[3];
        if start.y > y1 {
            Order2Curve::insert(
                DECREASING,
                &mut Order2InsertInputs {
                    curves,
                    coords_in: coords,
                    x0: coords[2],
                    y0: y1,
                    cx0: coords[0],
                    cy0: coords[1],
                    x1: start.x,
                    y1: start.y,
                },
            );
        } else if exact_eq(start.y, y1) && exact_eq(start.y, coords[1]) {
            // Do not add horizontal lines.
        } else {
            Order2Curve::insert(
                INCREASING,
                &mut Order2InsertInputs {
                    curves,
                    coords_in: coords,
                    x0: start.x,
                    y0: start.y,
                    cx0: coords[0],
                    cy0: coords[1],
                    x1: coords[2],
                    y1,
                },
            );
        }
    }

    /// Inserts a cubic (Java `insertCubic`;
    /// `coords` is `[cx0, cy0, cx1, cy1, x1, y1]`).
    pub fn insert_cubic(curves: &mut Vec<Rc<Curve>>, start: Point2d, coords: &[f64]) {
        let y1 = coords[5];
        if start.y > y1 {
            Order3Curve::insert(
                start.y,
                DECREASING,
                &mut InsertInputs {
                    curves,
                    x0: coords[4],
                    y0: y1,
                    cx0: coords[2],
                    cy0: coords[3],
                    cx1: coords[0],
                    cy1: coords[1],
                    x1: start.x,
                },
            );
        } else if exact_eq(start.y, y1)
            && exact_eq(start.y, coords[1])
            && exact_eq(start.y, coords[3])
        {
            // Do not add horizontal lines.
        } else {
            Order3Curve::insert(
                y1,
                INCREASING,
                &mut InsertInputs {
                    curves,
                    x0: start.x,
                    y0: start.y,
                    cx0: coords[0],
                    cy0: coords[1],
                    cx1: coords[2],
                    cy1: coords[3],
                    x1: coords[4],
                },
            );
        }
    }
}
