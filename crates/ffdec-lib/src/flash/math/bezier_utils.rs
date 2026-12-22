// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.BezierUtils`
//! (de Casteljau subdivision + closest-point
//! root finding; cubic support absent upstream
//! is preserved: only quadratic `Z_QUAD`
//! coefficients exist).
//!
//! Java instance methods port as associated
//! functions (the class is stateless).

use super::point2d::Point2d;

/// Bezier helpers (Java stateless class).
#[derive(Debug, Clone, Copy, Default)]
pub struct BezierUtils;

const MAX_DEPTH: i32 = 64;
const Z_QUAD: [f64; 6] = [1.0, 2.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];

impl BezierUtils {
    /// Flatness tolerance (Java `EPSILON`).
    #[must_use]
    pub fn epsilon() -> f64 {
        2_f64.powf(-65.0)
    }

    /// Point at `t` on the quadratic Bezier
    /// `p0,p1,p2` (Java `pointAt`).
    #[must_use]
    pub fn point_at(time_param: f64, p0: Point2d, p1: Point2d, p2: Point2d) -> Point2d {
        let xt = (1.0 - time_param) * (1.0 - time_param) * p0.x
            + 2.0 * (1.0 - time_param) * time_param * p1.x
            + time_param * time_param * p2.x;
        let yt = (1.0 - time_param) * (1.0 - time_param) * p0.y
            + 2.0 * (1.0 - time_param) * time_param * p1.y
            + time_param * time_param * p2.y;
        Point2d::new(xt, yt)
    }

    /// Closest-point parameter on the quadratic
    /// Bezier (Java `closestPointToBezier`).
    #[must_use]
    pub fn closest_point_to_bezier(
        point_val: Point2d,
        p0: Point2d,
        p1: Point2d,
        p2: Point2d,
    ) -> f64 {
        let d0 = p0.distance(&point_val);
        let d1 = p2.distance(&point_val);
        let v_input = [p0, p1, p2];
        let weight_val = Self::to_bezier_form(point_val, &v_input);
        let roots = Self::find_roots(&weight_val, 0);
        let (mut t_minimum, mut d_minimum) = if d0 < d1 { (0.0, d0) } else { (1.0, d1) };
        for time_param in roots {
            if (0.0..=1.0).contains(&time_param) {
                let pt = Self::point_at(time_param, p0, p1, p2);
                let delta = pt.distance(&point_val);
                if delta < d_minimum {
                    t_minimum = time_param;
                    d_minimum = delta;
                }
            }
        }
        t_minimum
    }

    fn to_bezier_form(point_val: Point2d, v_input: &[Point2d]) -> Vec<Point2d> {
        let term_count = v_input.len() - 1;
        let degree = 2 * term_count - 1;
        let gamma: Vec<Point2d> = v_input
            .iter()
            .map(|pt| Point2d::new(pt.x - point_val.x, pt.y - point_val.y))
            .collect();
        #[expect(
            clippy::cast_precision_loss,
            reason = "curve degree is a small integer"
        )]
        let sum_val = term_count as f64;
        let delta: Vec<Point2d> = (0..term_count)
            .map(|outer_idx| {
                Point2d::new(
                    sum_val * (v_input[outer_idx + 1].x - v_input[outer_idx].x),
                    sum_val * (v_input[outer_idx + 1].y - v_input[outer_idx].y),
                )
            })
            .collect();
        let mut cd: Vec<f64> = Vec::with_capacity(delta.len() * gamma.len());
        for di in &delta {
            for cp in &gamma {
                cd.push(di.x * cp.x + di.y * cp.y);
            }
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "curve degree is a small integer"
        )]
        let d_inv = 1.0 / degree as f64;
        #[expect(
            clippy::cast_precision_loss,
            reason = "curve degree is a small integer"
        )]
        let mut weight_val: Vec<Point2d> = (0..=degree)
            .map(|outer_idx| Point2d::new(outer_idx as f64 * d_inv, 0.0))
            .collect();
        let middle_val = term_count - 1;
        for third_idx in 0..=(term_count + middle_val) {
            let lb = third_idx.saturating_sub(middle_val);
            let ub = third_idx.min(term_count);
            for outer_idx in lb..=ub {
                let inner_idx = third_idx - outer_idx;
                let index = Self::linear_index(term_count + 1, inner_idx, outer_idx);
                let wt = weight_val[outer_idx + inner_idx];
                weight_val[outer_idx + inner_idx] =
                    Point2d::new(wt.x, wt.y + cd[index] * Z_QUAD[index]);
            }
        }
        weight_val
    }

    fn crossing_count(v_input: &[Point2d]) -> usize {
        let mut n_crossings = 0_usize;
        let mut old_sign: i32 = if v_input[0].y < 0.0 { -1 } else { 1 };
        for pt in v_input.iter().skip(1) {
            let sign: i32 = if pt.y < 0.0 { -1 } else { 1 };
            if sign != old_sign {
                n_crossings += 1;
            }
            old_sign = sign;
        }
        n_crossings
    }

    fn linear_index(term_count: usize, row: usize, col: usize) -> usize {
        row * term_count + col
    }

    /// de Casteljau subdivision (Java
    /// `subdivide`); appends left/right control
    /// cages to the output lists.
    pub fn subdivide(
        gamma: &[Point2d],
        time_param: f64,
        left: &mut Vec<Point2d>,
        right: &mut Vec<Point2d>,
    ) {
        let degree = gamma.len() - 1;
        let term_count = degree + 1;
        let mut point_val: Vec<Point2d> = gamma.to_vec();
        let t1 = 1.0 - time_param;
        for outer_idx in 1..=degree {
            for inner_idx in 0..=(degree - outer_idx) {
                let ij = Self::linear_index(term_count, outer_idx, inner_idx);
                let im1j = Self::linear_index(term_count, outer_idx - 1, inner_idx);
                let im1jp1 = Self::linear_index(term_count, outer_idx - 1, inner_idx + 1);
                let vertex = Point2d::new(
                    t1 * point_val[im1j].x + time_param * point_val[im1jp1].x,
                    t1 * point_val[im1j].y + time_param * point_val[im1jp1].y,
                );
                while ij >= point_val.len() {
                    point_val.push(Point2d::new(0.0, 0.0));
                }
                point_val[ij] = vertex;
            }
        }
        for inner_idx in 0..=degree {
            left.push(point_val[Self::linear_index(term_count, inner_idx, 0)]);
        }
        for inner_idx in 0..=degree {
            right.push(point_val[Self::linear_index(term_count, degree - inner_idx, inner_idx)]);
        }
    }

    fn is_control_polygon_linear(v_input: &[Point2d]) -> bool {
        let degree = v_input.len() - 1;
        let alpha = v_input[0].y - v_input[degree].y;
        let beta = v_input[degree].x - v_input[0].x;
        let gamma = v_input[0].x * v_input[degree].y - v_input[degree].x * v_input[0].y;
        let ab_squared = alpha * alpha + beta * beta;
        let mut distance: Vec<f64> = vec![0.0];
        for pt in v_input.iter().take(degree).skip(1) {
            let mut dist = alpha * pt.x + beta * pt.y + gamma;
            if dist > 0.0 {
                dist = (dist * dist) / ab_squared;
            }
            if dist < 0.0 {
                dist = -((dist * dist) / ab_squared);
            }
            distance.push(dist);
        }
        let mut max_distance_above: f64 = 0.0;
        let mut max_distance_below: f64 = 0.0;
        for dist in distance.iter().skip(1) {
            if *dist < 0.0 {
                max_distance_below = max_distance_below.min(*dist);
            }
            if *dist > 0.0 {
                max_distance_above = max_distance_above.max(*dist);
            }
        }
        let intercept = |max_dist: f64| -> f64 {
            // Implicit above/below line vs zero line (a1=0,b1=1,c1=0).
            let det = 0.0 * beta - alpha * 1.0;
            let d_inv = 1.0 / det;
            (1.0 * (gamma + max_dist) - beta * 0.0) * d_inv
        };
        let intercept1 = intercept(max_distance_above);
        let intercept2 = intercept(max_distance_below);
        let error = 0.5 * (intercept1.max(intercept2) - intercept1.min(intercept2));
        error < Self::epsilon()
    }

    fn find_roots(weight_val: &[Point2d], depth: i32) -> Vec<f64> {
        match Self::crossing_count(weight_val) {
            0 => Vec::new(),
            1 => {
                if depth >= MAX_DEPTH {
                    let middle_val = weight_val.len() - 1;
                    return vec![f64::midpoint(weight_val[0].x, weight_val[middle_val].x)];
                }
                if Self::is_control_polygon_linear(weight_val) {
                    return vec![Self::compute_x_intercept(weight_val)];
                }
                Self::recurse_roots(weight_val, depth)
            }
            _ => Self::recurse_roots(weight_val, depth),
        }
    }

    fn recurse_roots(weight_val: &[Point2d], depth: i32) -> Vec<f64> {
        let mut left: Vec<Point2d> = Vec::new();
        let mut right: Vec<Point2d> = Vec::new();
        Self::subdivide(weight_val, 0.5, &mut left, &mut right);
        let mut time_param = Self::find_roots(&left, depth + 1);
        time_param.extend(Self::find_roots(&right, depth + 1));
        time_param
    }

    fn compute_x_intercept(v_input: &[Point2d]) -> f64 {
        let degree = v_input.len() - 1;
        let xnm = v_input[degree].x - v_input[0].x;
        let ynm = v_input[degree].y - v_input[0].y;
        let xmk = v_input[0].x;
        let ymk = v_input[0].y;
        let det_inv = -1.0 / ynm;
        (xnm * ymk - ynm * xmk) * det_inv
    }
}
