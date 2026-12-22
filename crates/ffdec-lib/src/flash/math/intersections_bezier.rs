// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Intersections` Bezier intersection methods
//! split from `intersections.rs` (Java
//! `intersectBezier2Bezier2*` /
//! `intersectBezier2Line*`).

#![expect(
    clippy::float_cmp,
    reason = "bezier intersection tests compare copied control points and parameters for exact identity"
)]

use super::intersections::{FLATNESS, Intersections, add, dot, lerp, max_pt, min_pt, multiply};
use super::point2d::Point2d;
use super::polynomial::Polynomial;

impl Intersections {
    /// Bezier/Bezier intersection (Java
    /// `intersectBezier2Bezier2`, Bezout matrix).
    #[must_use]
    pub fn intersect_bezier2_bezier2(
        a1: &Point2d,
        a2: &Point2d,
        a3: &Point2d,
        b1: &Point2d,
        b2: &Point2d,
        b3: &Point2d,
    ) -> Vec<Point2d> {
        let mut result: Vec<Point2d> = Vec::new();
        let pa = multiply(a2, -2.0);
        let horizontal_pos = add(&pa, a3);
        let c12 = add(a1, &horizontal_pos);
        let pa2 = multiply(a1, -2.0);
        let pb = multiply(a2, 2.0);
        let c11 = add(&pa2, &pb);
        let c10 = Point2d::new(a1.x, a1.y);
        let pa3 = multiply(b2, -2.0);
        let c22 = add(b1, &add(&pa3, b3));
        let pa4 = multiply(b1, -2.0);
        let pb2 = multiply(b2, 2.0);
        let c21 = add(&pa4, &pb2);
        let c20 = Point2d::new(b1.x, b1.y);
        let alpha = c12.x * c11.y - c11.x * c12.y;
        let beta = c22.x * c11.y - c11.x * c22.y;
        let gamma = c21.x * c11.y - c11.x * c21.y;
        let delta = c11.x * (c10.y - c20.y) + c11.y * (-c10.x + c20.x);
        let epsilon = c22.x * c12.y - c12.x * c22.y;
        let factor = c21.x * c12.y - c12.x * c21.y;
        let gain = c12.x * (c10.y - c20.y) + c12.y * (-c10.x + c20.x);
        let mut poly = Polynomial::new(&[
            -epsilon * epsilon,
            -2.0 * epsilon * factor,
            alpha * beta - factor * factor - 2.0 * epsilon * gain,
            alpha * gamma - 2.0 * factor * gain,
            alpha * delta - gain * gain,
        ]);
        let roots = poly.get_roots();
        for sum_val in roots {
            if (0.0..=1.0).contains(&sum_val) {
                let mut xp = Polynomial::new(&[
                    c12.x,
                    c11.x,
                    c10.x - c20.x - sum_val * c21.x - sum_val * sum_val * c22.x,
                ]);
                xp.simplify_equals();
                let x_roots = xp.get_roots();
                let mut yp = Polynomial::new(&[
                    c12.y,
                    c11.y,
                    c10.y - c20.y - sum_val * c21.y - sum_val * sum_val * c22.y,
                ]);
                yp.simplify_equals();
                let y_roots = yp.get_roots();
                if !x_roots.is_empty() && !y_roots.is_empty() {
                    let tolerance = 1e-4;
                    'check_roots: for x_root in &x_roots {
                        if (0.0..=1.0).contains(x_root) {
                            for y_root in &y_roots {
                                if (x_root - y_root).abs() < tolerance {
                                    let res = add(
                                        &multiply(&c22, sum_val * sum_val),
                                        &add(&multiply(&c21, sum_val), &c20),
                                    );
                                    if !result.contains(&res) {
                                        result.push(res);
                                    }
                                    break 'check_roots;
                                }
                            }
                        }
                    }
                }
            }
        }
        if a1 == b1 && !result.contains(a1) {
            result.insert(0, *a1);
        }
        if a3 == b3 && !result.contains(a3) {
            result.push(*a3);
        }
        if a1 == b3 && !result.contains(a1) {
            result.insert(0, *a1);
        }
        if a3 == b1 && !result.contains(a3) {
            result.insert(0, *a3);
        }
        result
    }

    /// Slow Bezier/line intersection (Java
    /// `intersectBezier2LineSlow`).
    #[must_use]
    pub fn intersect_bezier2_line_slow(
        p1: &Point2d,
        p2: &Point2d,
        p3: &Point2d,
        a1: &Point2d,
        a2: &Point2d,
    ) -> Vec<Point2d> {
        let point_val = Self::quadratic_bezier_to_polyline_flat(p1, p2, p3, Some(FLATNESS));
        Self::intersect_line_polyline(a1, a2, &point_val)
    }

    /// Bezier/line intersection (Java
    /// `intersectBezier2Line`).
    #[must_use]
    pub fn intersect_bezier2_line(
        p1: &Point2d,
        p2: &Point2d,
        p3: &Point2d,
        a1: &Point2d,
        a2: &Point2d,
    ) -> Vec<Point2d> {
        let min = min_pt(a1, a2);
        let max = max_pt(a1, a2);
        let mut result: Vec<Point2d> = Vec::new();
        let alpha = multiply(p2, -2.0);
        let c2 = add(p1, &add(&alpha, p3));
        let a1m = multiply(p1, -2.0);
        let beta = multiply(p2, 2.0);
        let c1 = add(&a1m, &beta);
        let c0 = Point2d::new(p1.x, p1.y);
        let term_count = Point2d::new(a1.y - a2.y, a2.x - a1.x);
        let cl = a1.x * a2.y - a2.x * a1.y;
        let mut poly = Polynomial::new(&[
            dot(&term_count, &c2),
            dot(&term_count, &c1),
            dot(&term_count, &c0) + cl,
        ]);
        let roots = poly.get_roots();
        for time_param in roots {
            if (0.0..=1.0).contains(&time_param) {
                let p4 = lerp(p1, p2, time_param);
                let p5 = lerp(p2, p3, time_param);
                let p6 = lerp(&p4, &p5, time_param);
                if a1.x == a2.x {
                    if min.y <= p6.y && p6.y <= max.y {
                        result.push(p6);
                    }
                } else if a1.y == a2.y {
                    if min.x <= p6.x && p6.x <= max.x {
                        result.push(p6);
                    }
                } else if min.x <= p6.x && p6.x <= max.x && min.y <= p6.y && p6.y <= max.y {
                    result.push(p6);
                }
            }
        }
        if a1 == p1 && !result.contains(a1) {
            result.insert(0, *a1);
        }
        if a2 == p3 && !result.contains(a2) {
            result.push(*a2);
        }
        if a1 == p3 && !result.contains(a1) {
            result.insert(0, *a1);
        }
        if a2 == p1 && !result.contains(a2) {
            result.insert(0, *a2);
        }
        result
    }
}
