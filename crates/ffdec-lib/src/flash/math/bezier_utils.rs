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

#![expect(
    clippy::many_single_char_names,
    reason = "Java local variable names preserved in the port"
)]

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
    pub fn point_at(t: f64, p0: Point2d, p1: Point2d, p2: Point2d) -> Point2d {
        let xt = (1.0 - t) * (1.0 - t) * p0.x + 2.0 * (1.0 - t) * t * p1.x + t * t * p2.x;
        let yt = (1.0 - t) * (1.0 - t) * p0.y + 2.0 * (1.0 - t) * t * p1.y + t * t * p2.y;
        Point2d::new(xt, yt)
    }

    /// Closest-point parameter on the quadratic
    /// Bezier (Java `closestPointToBezier`).
    #[must_use]
    pub fn closest_point_to_bezier(p: Point2d, p0: Point2d, p1: Point2d, p2: Point2d) -> f64 {
        let d0 = p0.distance(&p);
        let d1 = p2.distance(&p);
        let v = [p0, p1, p2];
        let w = Self::to_bezier_form(p, &v);
        let roots = Self::find_roots(&w, 0);
        let (mut t_minimum, mut d_minimum) = if d0 < d1 { (0.0, d0) } else { (1.0, d1) };
        for t in roots {
            if (0.0..=1.0).contains(&t) {
                let pt = Self::point_at(t, p0, p1, p2);
                let d = pt.distance(&p);
                if d < d_minimum {
                    t_minimum = t;
                    d_minimum = d;
                }
            }
        }
        t_minimum
    }

    fn to_bezier_form(p: Point2d, v: &[Point2d]) -> Vec<Point2d> {
        let n = v.len() - 1;
        let degree = 2 * n - 1;
        let c: Vec<Point2d> = v
            .iter()
            .map(|pt| Point2d::new(pt.x - p.x, pt.y - p.y))
            .collect();
        #[expect(
            clippy::cast_precision_loss,
            reason = "curve degree is a small integer"
        )]
        let s = n as f64;
        let d: Vec<Point2d> = (0..n)
            .map(|i| Point2d::new(s * (v[i + 1].x - v[i].x), s * (v[i + 1].y - v[i].y)))
            .collect();
        let mut cd: Vec<f64> = Vec::with_capacity(d.len() * c.len());
        for di in &d {
            for cp in &c {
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
        let mut w: Vec<Point2d> = (0..=degree)
            .map(|i| Point2d::new(i as f64 * d_inv, 0.0))
            .collect();
        let m = n - 1;
        for k in 0..=(n + m) {
            let lb = k.saturating_sub(m);
            let ub = k.min(n);
            for i in lb..=ub {
                let j = k - i;
                let index = Self::linear_index(n + 1, j, i);
                let wt = w[i + j];
                w[i + j] = Point2d::new(wt.x, wt.y + cd[index] * Z_QUAD[index]);
            }
        }
        w
    }

    fn crossing_count(v: &[Point2d]) -> usize {
        let mut n_crossings = 0_usize;
        let mut old_sign: i32 = if v[0].y < 0.0 { -1 } else { 1 };
        for pt in v.iter().skip(1) {
            let sign: i32 = if pt.y < 0.0 { -1 } else { 1 };
            if sign != old_sign {
                n_crossings += 1;
            }
            old_sign = sign;
        }
        n_crossings
    }

    fn linear_index(n: usize, row: usize, col: usize) -> usize {
        row * n + col
    }

    /// de Casteljau subdivision (Java
    /// `subdivide`); appends left/right control
    /// cages to the output lists.
    pub fn subdivide(c: &[Point2d], t: f64, left: &mut Vec<Point2d>, right: &mut Vec<Point2d>) {
        let degree = c.len() - 1;
        let n = degree + 1;
        let mut p: Vec<Point2d> = c.to_vec();
        let t1 = 1.0 - t;
        for i in 1..=degree {
            for j in 0..=(degree - i) {
                let ij = Self::linear_index(n, i, j);
                let im1j = Self::linear_index(n, i - 1, j);
                let im1jp1 = Self::linear_index(n, i - 1, j + 1);
                let vertex = Point2d::new(
                    t1 * p[im1j].x + t * p[im1jp1].x,
                    t1 * p[im1j].y + t * p[im1jp1].y,
                );
                while ij >= p.len() {
                    p.push(Point2d::new(0.0, 0.0));
                }
                p[ij] = vertex;
            }
        }
        for j in 0..=degree {
            left.push(p[Self::linear_index(n, j, 0)]);
        }
        for j in 0..=degree {
            right.push(p[Self::linear_index(n, degree - j, j)]);
        }
    }

    fn is_control_polygon_linear(v: &[Point2d]) -> bool {
        let degree = v.len() - 1;
        let a = v[0].y - v[degree].y;
        let b = v[degree].x - v[0].x;
        let c = v[0].x * v[degree].y - v[degree].x * v[0].y;
        let ab_squared = a * a + b * b;
        let mut distance: Vec<f64> = vec![0.0];
        for pt in v.iter().take(degree).skip(1) {
            let mut dist = a * pt.x + b * pt.y + c;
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
            let det = 0.0 * b - a * 1.0;
            let d_inv = 1.0 / det;
            (1.0 * (c + max_dist) - b * 0.0) * d_inv
        };
        let intercept1 = intercept(max_distance_above);
        let intercept2 = intercept(max_distance_below);
        let error = 0.5 * (intercept1.max(intercept2) - intercept1.min(intercept2));
        error < Self::epsilon()
    }

    fn find_roots(w: &[Point2d], depth: i32) -> Vec<f64> {
        match Self::crossing_count(w) {
            0 => Vec::new(),
            1 => {
                if depth >= MAX_DEPTH {
                    let m = w.len() - 1;
                    return vec![f64::midpoint(w[0].x, w[m].x)];
                }
                if Self::is_control_polygon_linear(w) {
                    return vec![Self::compute_x_intercept(w)];
                }
                Self::recurse_roots(w, depth)
            }
            _ => Self::recurse_roots(w, depth),
        }
    }

    fn recurse_roots(w: &[Point2d], depth: i32) -> Vec<f64> {
        let mut left: Vec<Point2d> = Vec::new();
        let mut right: Vec<Point2d> = Vec::new();
        Self::subdivide(w, 0.5, &mut left, &mut right);
        let mut t = Self::find_roots(&left, depth + 1);
        t.extend(Self::find_roots(&right, depth + 1));
        t
    }

    fn compute_x_intercept(v: &[Point2d]) -> f64 {
        let degree = v.len() - 1;
        let xnm = v[degree].x - v[0].x;
        let ynm = v[degree].y - v[0].y;
        let xmk = v[0].x;
        let ymk = v[0].y;
        let det_inv = -1.0 / ynm;
        (xnm * ymk - ynm * xmk) * det_inv
    }
}
