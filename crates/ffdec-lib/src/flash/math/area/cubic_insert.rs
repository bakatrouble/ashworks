// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Order3.insert`/`addInstance`/
//! `getHorizontalParams`/`split` statics split
//! from `cubic_curve.rs` (Java `Order3`).

use crate::flash::math::area::cubic_curve::Order3CurveInputs;
use std::rc::Rc;

use super::cubic_curve::Order3Curve;
use super::curve::{Curve, DECREASING};
use super::quadratic_equation::QuadraticEquation;
use crate::numconv::wrap_usize_i32;

/// Read-only inputs of [`add_instance`].
pub struct AddInstanceInputs<'a> {
    pub curves: &'a mut Vec<Rc<Curve>>,
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub cx1: f64,
    pub cy1: f64,
    pub x1: f64,
}

/// Read-only inputs of [`insert`].
pub struct InsertInputs<'a> {
    pub curves: &'a mut Vec<Rc<Curve>>,
    pub x0: f64,
    pub y0: f64,
    pub cx0: f64,
    pub cy0: f64,
    pub cx1: f64,
    pub cy1: f64,
    pub x1: f64,
}

impl Order3Curve {
    /// Inserts a cubic into `curves` (Java
    /// `Order3.insert` + `addInstance`).
    pub fn insert(y1: f64, direction: i32, inputs: &mut InsertInputs<'_>) {
        let curves = &mut *inputs.curves;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let cx0 = inputs.cx0;
        let cy0 = inputs.cy0;
        let cx1 = inputs.cx1;
        let cy1 = inputs.cy1;
        let x1 = inputs.x1;

        let mut tmp = [0.0_f64; 24];
        let mut numparams = Self::get_horizontal_params(y0, cy0, cy1, y1, &mut tmp);
        if numparams == 0 {
            Self::add_instance(
                y1,
                direction,
                &mut AddInstanceInputs {
                    curves,
                    x0,
                    y0,
                    cx0,
                    cy0,
                    cx1,
                    cy1,
                    x1,
                },
            );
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
            let idx = wrap_usize_i32(index);
            Self::add_instance(
                tmp[idx + 7],
                direction,
                &mut AddInstanceInputs {
                    curves,
                    x0: tmp[idx],
                    y0: tmp[idx + 1],
                    cx0: tmp[idx + 2],
                    cy0: tmp[idx + 3],
                    cx1: tmp[idx + 4],
                    cy1: tmp[idx + 5],
                    x1: tmp[idx + 6],
                },
            );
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
    pub fn add_instance(y1: f64, direction: i32, inputs: &mut AddInstanceInputs<'_>) {
        let curves = &mut *inputs.curves;
        let x0 = inputs.x0;
        let y0 = inputs.y0;
        let cx0 = inputs.cx0;
        let cy0 = inputs.cy0;
        let cx1 = inputs.cx1;
        let cy1 = inputs.cy1;
        let x1 = inputs.x1;

        if y0 > y1 {
            curves.push(Rc::new(Curve::Order3(Order3Curve::new(
                -direction,
                &Order3CurveInputs {
                    x0: x1,
                    y0: y1,
                    cx0: cx1,
                    cy0_in: cy1,
                    cx1: cx0,
                    cy1_in: cy0,
                    x1: x0,
                    y1: y0,
                },
            ))));
        } else if y1 > y0 {
            curves.push(Rc::new(Curve::Order3(Order3Curve::new(
                direction,
                &Order3CurveInputs {
                    x0,
                    y0,
                    cx0,
                    cy0_in: cy0,
                    cx1,
                    cy1_in: cy1,
                    x1,
                    y1,
                },
            ))));
        }
    }

    /// Horizontal parameters (Java
    /// `getHorizontalParams`).
    #[must_use]
    pub fn get_horizontal_params(
        c0: f64,
        near_control: f64,
        far_control: f64,
        c1_in: f64,
        ret: &mut [f64],
    ) -> i32 {
        if c0 <= near_control && near_control <= far_control && far_control <= c1_in {
            return 0;
        }
        let mut c1 = c1_in;
        let mut far_delta = far_control;
        let mut near_delta = near_control;
        c1 -= far_delta;
        far_delta -= near_delta;
        near_delta -= c0;
        ret[0] = near_delta;
        ret[1] = (far_delta - near_delta) * 2.0;
        ret[2] = c1 - far_delta - far_delta + near_delta;
        let mut eqn = [ret[0], ret[1], ret[2]];
        let mut res = [0.0_f64; 3];
        let numroots = QuadraticEquation::solve(&mut eqn, &mut res);
        let mut j = 0_i32;
        if numroots > 0 {
            for i in 0..numroots {
                let t = res[wrap_usize_i32(i)];
                if t > 0.0 && t < 1.0 {
                    ret[wrap_usize_i32(j)] = t;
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
        let mut tail_ctrl = [coords[pos + 4], coords[pos + 5]];
        let end_blend = [
            tail_ctrl[0] + (coords[pos + 12] - tail_ctrl[0]) * t,
            tail_ctrl[1] + (coords[pos + 13] - tail_ctrl[1]) * t,
        ];
        let start_pt = [coords[pos], coords[pos + 1]];
        let src_ctrl = [coords[pos + 2], coords[pos + 3]];
        let start_blend = [
            start_pt[0] + (src_ctrl[0] - start_pt[0]) * t,
            start_pt[1] + (src_ctrl[1] - start_pt[1]) * t,
        ];
        let ctrl_blend = [
            src_ctrl[0] + (tail_ctrl[0] - src_ctrl[0]) * t,
            src_ctrl[1] + (tail_ctrl[1] - src_ctrl[1]) * t,
        ];
        tail_ctrl = [
            ctrl_blend[0] + (end_blend[0] - ctrl_blend[0]) * t,
            ctrl_blend[1] + (end_blend[1] - ctrl_blend[1]) * t,
        ];
        let ctrl_final = [
            start_blend[0] + (ctrl_blend[0] - start_blend[0]) * t,
            start_blend[1] + (ctrl_blend[1] - start_blend[1]) * t,
        ];
        coords[pos + 2] = start_blend[0];
        coords[pos + 3] = start_blend[1];
        coords[pos + 4] = ctrl_final[0];
        coords[pos + 5] = ctrl_final[1];
        coords[pos + 6] = ctrl_final[0] + (tail_ctrl[0] - ctrl_final[0]) * t;
        coords[pos + 7] = ctrl_final[1] + (tail_ctrl[1] - ctrl_final[1]) * t;
        coords[pos + 8] = tail_ctrl[0];
        coords[pos + 9] = tail_ctrl[1];
        coords[pos + 10] = end_blend[0];
        coords[pos + 11] = end_blend[1];
    }
}
