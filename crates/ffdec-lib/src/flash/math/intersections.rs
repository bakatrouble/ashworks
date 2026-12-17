// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.Intersections`
//! (based on kld-intersections; Java
//! `Point2D`/`Rectangle2D` port as
//! `Point2d`/`Rect2d`).

#![allow(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]
#![allow(
    clippy::many_single_char_names,
    reason = "Java local variable names preserved in the port"
)]

use super::point2d::{Point2d, Rect2d};

/// Intersection helpers (Java stateless class).
#[derive(Debug, Clone, Copy, Default)]
pub struct Intersections;

pub(super) const FLATNESS: f64 = 0.01;

pub(super) fn min_pt(p1: &Point2d, p2: &Point2d) -> Point2d {
    Point2d::new(p1.x.min(p2.x), p1.y.min(p2.y))
}

pub(super) fn max_pt(p1: &Point2d, p2: &Point2d) -> Point2d {
    Point2d::new(p1.x.max(p2.x), p1.y.max(p2.y))
}

pub(super) fn multiply(p: &Point2d, scalar: f64) -> Point2d {
    Point2d::new(p.x * scalar, p.y * scalar)
}

pub(super) fn add(p1: &Point2d, p2: &Point2d) -> Point2d {
    Point2d::new(p1.x + p2.x, p1.y + p2.y)
}

pub(super) fn lerp(p1: &Point2d, p2: &Point2d, t: f64) -> Point2d {
    let omt = 1.0 - t;
    Point2d::new(p1.x * omt + p2.x * t, p1.y * omt + p2.y * t)
}

fn vector_from_points(p1: &Point2d, p2: &Point2d) -> Point2d {
    Point2d::new(p2.x - p1.x, p2.y - p1.y)
}

fn subtract(p1: &Point2d, p2: &Point2d) -> Point2d {
    Point2d::new(p1.x - p2.x, p1.y - p2.y)
}

pub(super) fn dot(p1: &Point2d, p2: &Point2d) -> f64 {
    p1.x * p2.x + p1.y * p2.y
}

fn project(p1: &Point2d, that: &Point2d) -> Point2d {
    let percent = dot(p1, that) / dot(that, that);
    multiply(that, percent)
}

fn perpendicular(p1: &Point2d, that: &Point2d) -> Point2d {
    subtract(p1, &project(p1, that))
}

fn vector_length(p: &Point2d) -> f64 {
    (p.x * p.x + p.y * p.y).sqrt()
}

fn tesselate_interior(
    flatness: f64,
    zero_vector: &Point2d,
    p1: &Point2d,
    p2: &Point2d,
    p3: &Point2d,
    points: &mut Vec<Point2d>,
) {
    let p4 = lerp(p1, p2, 0.5);
    let p5 = lerp(p2, p3, 0.5);
    let p6 = lerp(&p4, &p5, 0.5);
    let baseline = vector_from_points(p1, p3);
    let tangent = vector_from_points(p1, p2);
    let mut dmax = 0.0;
    if zero_vector != &tangent {
        let perp = perpendicular(&baseline, &tangent);
        dmax = vector_length(&perp);
    }
    if dmax > flatness {
        tesselate_interior(flatness, zero_vector, p1, &p4, &p6, points);
        points.push(Point2d::new(p6.x, p6.y));
        tesselate_interior(flatness, zero_vector, &p6, &p5, p3, points);
    } else {
        points.push(Point2d::new(p6.x, p6.y));
    }
}

impl Intersections {
    /// Converts a quadratic Bezier to a polyline
    /// (Java `quadraticBezierToToPolyline`).
    #[must_use]
    pub fn quadratic_bezier_to_polyline(p1: &Point2d, p2: &Point2d, p3: &Point2d) -> Vec<Point2d> {
        Self::quadratic_bezier_to_polyline_flat(p1, p2, p3, None)
    }

    /// Converts with a flatness bound.
    #[must_use]
    pub fn quadratic_bezier_to_polyline_flat(
        p1: &Point2d,
        p2: &Point2d,
        p3: &Point2d,
        flatness: Option<f64>,
    ) -> Vec<Point2d> {
        let mut points: Vec<Point2d> = Vec::new();
        let zero_vector = Point2d::new(0.0, 0.0);
        let flatness = flatness.unwrap_or(1.0);
        points.push(*p1);
        tesselate_interior(flatness, &zero_vector, p1, p2, p3, &mut points);
        points.push(*p3);
        points
    }

    pub(super) fn intersect_line_polyline(
        a1: &Point2d,
        a2: &Point2d,
        points: &[Point2d],
    ) -> Vec<Point2d> {
        let mut result: Vec<Point2d> = Vec::new();
        for i in 0..points.len().saturating_sub(1) {
            let inter = Self::intersect_line_line(a1, a2, &points[i], &points[i + 1], false);
            for p in inter {
                if !result.contains(&p) {
                    result.push(p);
                }
            }
        }
        result
    }

    pub(super) fn intersect_polyline_polyline(
        points1: &[Point2d],
        points2: &[Point2d],
    ) -> Vec<Point2d> {
        let mut result: Vec<Point2d> = Vec::new();
        for i in 0..points1.len().saturating_sub(1) {
            let inter = Self::intersect_line_polyline(&points1[i], &points1[i + 1], points2);
            result.extend(inter);
        }
        result
    }

    /// Slow Bezier/Bezier intersection via
    /// polylines (Java `intersectBezier2Bezier2Slow`).
    #[must_use]
    pub fn intersect_bezier2_bezier2_slow(
        a1: &Point2d,
        a2: &Point2d,
        a3: &Point2d,
        b1: &Point2d,
        b2: &Point2d,
        b3: &Point2d,
    ) -> Vec<Point2d> {
        let a = Self::quadratic_bezier_to_polyline_flat(a1, a2, a3, Some(FLATNESS));
        let b = Self::quadratic_bezier_to_polyline_flat(b1, b2, b3, Some(FLATNESS));
        Self::intersect_polyline_polyline(&a, &b)
    }

    /// Rectangle intersection test (Java
    /// `rectIntersection`; touching counts).
    #[must_use]
    pub fn rect_intersection(r1: &Rect2d, r2: &Rect2d) -> bool {
        let xmin = r1.x.max(r2.x);
        let xmax = (r1.x + r1.width).min(r2.x + r2.width);
        if xmax.total_cmp(&xmin) != std::cmp::Ordering::Less {
            let ymin = r1.y.max(r2.y);
            let ymax = (r1.y + r1.height).min(r2.y + r2.height);
            if ymax.total_cmp(&ymin) != std::cmp::Ordering::Less {
                return true;
            }
        }
        false
    }

    /// Bounding box of points (Java `getBBox`).
    #[must_use]
    pub fn get_bbox(points: &[Point2d]) -> Rect2d {
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for p in points {
            if p.x < min_x {
                min_x = p.x;
            }
            if p.x > max_x {
                max_x = p.x;
            }
            if p.y < min_y {
                min_y = p.y;
            }
            if p.y > max_y {
                max_y = p.y;
            }
        }
        Rect2d::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Line/line intersection (Java
    /// `intersectLineLine`).
    #[must_use]
    #[allow(
        clippy::similar_names,
        reason = "ua_t/ub_t mirror the Java parameter names"
    )]
    pub fn intersect_line_line(
        a1in: &Point2d,
        a2in: &Point2d,
        b1in: &Point2d,
        b2in: &Point2d,
        add_coincident: bool,
    ) -> Vec<Point2d> {
        let mut result: Vec<Point2d> = Vec::new();
        let mut a1 = *a1in;
        let mut a2 = *a2in;
        let mut b1 = *b1in;
        let mut b2 = *b2in;
        let ua_t = (b2.x - b1.x) * (a1.y - b1.y) - (b2.y - b1.y) * (a1.x - b1.x);
        let ub_t = (a2.x - a1.x) * (a1.y - b1.y) - (a2.y - a1.y) * (a1.x - b1.x);
        let u_b = (b2.y - b1.y) * (a2.x - a1.x) - (b2.x - b1.x) * (a2.y - a1.y);
        if u_b != 0.0 {
            let ua = ua_t / u_b;
            let ub = ub_t / u_b;
            if (0.0..=1.0).contains(&ua) && (0.0..=1.0).contains(&ub) {
                result.push(Point2d::new(
                    a1.x + ua * (a2.x - a1.x),
                    a1.y + ua * (a2.y - a1.y),
                ));
            }
        } else if ua_t == 0.0 || ub_t == 0.0 {
            if !add_coincident {
                return result;
            }
            let (mut a_first, mut a_second, mut b_first, mut b_second);
            if a1.x == b1.x && a2.x == b2.x && a1.x == a2.x {
                a_first = a1.y;
                a_second = a2.y;
                b_first = b1.y;
                b_second = b2.y;
            } else {
                a_first = a1.x;
                a_second = a2.x;
                b_first = b1.x;
                b_second = b2.x;
            }
            if a_first > a_second {
                std::mem::swap(&mut a_first, &mut a_second);
            }
            if b_first > b_second {
                std::mem::swap(&mut b_first, &mut b_second);
            }
            if b_first < a_first {
                std::mem::swap(&mut b1, &mut a1);
                std::mem::swap(&mut b2, &mut a2);
                std::mem::swap(&mut b_first, &mut a_first);
            }
            if a_second < b_first {
                return result;
            }
            if a_second == b_first {
                return result;
            }
            result.push(b1);
            result.push(a2);
        }
        result
    }
}
