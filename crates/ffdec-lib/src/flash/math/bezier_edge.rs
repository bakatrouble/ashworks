// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.BezierEdge`
//! (core edge model; `yAt`/`quadraticBBox`
//! helpers split into `bezier_edge_eval`).

#![allow(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]

use super::bezier_utils::BezierUtils;
use super::intersections::Intersections;
use super::point2d::{Point2d, Rect2d, java_round};

/// Bezier edge (Java `BezierEdge`): 2 points for
/// a line, 3 for a quadratic curve.
#[derive(Debug, Clone)]
pub struct BezierEdge {
    /// Control points (Java `points`).
    pub points: Vec<Point2d>,
    rev_points: Vec<Point2d>,
    hash: i32,
    rev_hash: i32,
    bbox_rect: Rect2d,
    empty: bool,
}

/// Java `List.hashCode` over point hash codes.
fn points_hash(points: &[Point2d]) -> i32 {
    let mut hash: i32 = 1;
    for p in points {
        hash = 31_i32.wrapping_mul(hash).wrapping_add(p.java_hash_code());
    }
    hash
}

/// Java `DecimalFormat("0.###")` rendering
/// (half-even rounding to 3 decimals, trailing
/// zeros trimmed).
fn format_decimal_3(value: f64) -> String {
    let rounded = (value * 1000.0).round_ties_even() / 1000.0;
    let text = format!("{rounded:.3}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Java `Double.toString` approximation for
/// coordinate magnitudes (integral values print
/// with a trailing `.0`).
fn java_double_to_string(value: f64) -> String {
    if value.is_finite() && value == value.trunc() && value.abs() < 1e7 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

impl BezierEdge {
    /// Minimum edge size (Java `MIN_SIZE`).
    pub const MIN_SIZE: f64 = 0.5;
    /// Rounding divisor (Java `ROUND_VALUE`).
    pub const ROUND_VALUE: f64 = 2.0;

    /// Edge from a point list (Java
    /// `BezierEdge(List<Point2D>)`).
    #[must_use]
    pub fn from_points(points: Vec<Point2d>) -> Self {
        let mut edge = Self {
            points,
            rev_points: Vec::new(),
            hash: 0,
            rev_hash: 0,
            bbox_rect: Rect2d::default(),
            empty: false,
        };
        edge.calc_params();
        edge
    }

    /// Line edge (Java `(x0,y0,x1,y1)`).
    #[must_use]
    pub fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self::from_points(vec![Point2d::new(x0, y0), Point2d::new(x1, y1)])
    }

    /// Quadratic edge (Java `(x0,y0,cx,cy,x1,y1)`).
    #[must_use]
    pub fn quad(x0: f64, y0: f64, cx: f64, cy: f64, x1: f64, y1: f64) -> Self {
        Self::from_points(vec![
            Point2d::new(x0, y0),
            Point2d::new(cx, cy),
            Point2d::new(x1, y1),
        ])
    }

    fn calc_params(&mut self) {
        if self.points.len() == 2 {
            let mut min_x = f64::MAX;
            let mut min_y = f64::MAX;
            let mut max_x = f64::MIN;
            let mut max_y = f64::MIN;
            for p in &self.points {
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
            self.bbox_rect = Rect2d::new(min_x, min_y, max_x - min_x, max_y - min_y);
        } else {
            self.bbox_rect = super::bezier_edge_eval::quadratic_bbox(
                &self.points[0],
                &self.points[1],
                &self.points[2],
            );
        }
        self.hash = points_hash(&self.points);
        let mut rev: Vec<Point2d> = Vec::with_capacity(self.points.len());
        for i in (0..self.points.len()).rev() {
            rev.push(self.points[i]);
        }
        self.rev_points = rev;
        self.rev_hash = points_hash(&self.rev_points);
        self.empty = true;
        let p1 = *self.get_begin_point();
        for pt in self.points.iter().skip(1) {
            if pt != &p1 {
                self.empty = false;
                break;
            }
        }
    }

    /// Whether every point coincides (Java
    /// `isEmpty`).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.empty
    }

    /// Begin point (Java `getBeginPoint`).
    #[must_use]
    pub fn get_begin_point(&self) -> &Point2d {
        &self.points[0]
    }

    /// End point (Java `getEndPoint`).
    #[must_use]
    pub fn get_end_point(&self) -> &Point2d {
        &self.points[self.points.len() - 1]
    }

    /// Sets the begin point (Java
    /// `setBeginPoint`).
    pub fn set_begin_point(&mut self, p: Point2d) {
        self.points[0] = p;
        self.calc_params();
    }

    /// Sets the end point (Java `setEndPoint`).
    pub fn set_end_point(&mut self, p: Point2d) {
        let last = self.points.len() - 1;
        self.points[last] = p;
        self.calc_params();
    }

    /// Point at `t` (Java `pointAt`).
    #[must_use]
    pub fn point_at(&self, t: f64) -> Point2d {
        if self.points.len() == 2 {
            let x = (1.0 - t) * self.points[0].x + t * self.points[1].x;
            let y = (1.0 - t) * self.points[0].y + t * self.points[1].y;
            Point2d::new(x, y)
        } else {
            let x = (1.0 - t) * (1.0 - t) * self.points[0].x
                + 2.0 * t * (1.0 - t) * self.points[1].x
                + t * t * self.points[2].x;
            let y = (1.0 - t) * (1.0 - t) * self.points[0].y
                + 2.0 * t * (1.0 - t) * self.points[1].y
                + t * t * self.points[2].y;
            Point2d::new(x, y)
        }
    }

    /// Bounding box (Java `bbox`).
    #[must_use]
    pub const fn bbox(&self) -> Rect2d {
        self.bbox_rect
    }

    /// Area measure with a minimum size (Java
    /// `area`).
    #[must_use]
    pub fn area(&self) -> f64 {
        let rect = self.bbox();
        let mut w = rect.width();
        let mut h = rect.height();
        if w < Self::MIN_SIZE {
            w = Self::MIN_SIZE;
        }
        if h < Self::MIN_SIZE {
            h = Self::MIN_SIZE;
        }
        w * h
    }

    pub(super) fn rect_intersection(r1: &Rect2d, r2: &Rect2d) -> bool {
        Intersections::rect_intersection(r1, r2)
    }

    /// Debug rendering (Java `toString`).
    #[must_use]
    pub fn to_debug_string(&self) -> String {
        let parts: Vec<String> = self
            .points
            .iter()
            .map(|p| {
                format!(
                    "[{},{}]",
                    java_double_to_string(p.x),
                    java_double_to_string(p.y)
                )
            })
            .collect();
        format!("{{{}}}", parts.join("-"))
    }

    /// SVG path rendering (Java `toSvg`).
    #[must_use]
    pub fn to_svg(&self) -> String {
        let mut ret = String::new();
        ret.push_str("M ");
        ret.push_str(&format_decimal_3(self.points[0].x));
        ret.push(' ');
        ret.push_str(&format_decimal_3(self.points[0].y));
        ret.push(' ');
        if self.points.len() == 3 {
            ret.push_str("Q ");
        } else {
            ret.push_str("L ");
        }
        ret.push_str(&format_decimal_3(self.points[1].x));
        ret.push(' ');
        ret.push_str(&format_decimal_3(self.points[1].y));
        if self.points.len() == 3 {
            ret.push(' ');
            ret.push_str(&format_decimal_3(self.points[2].x));
            ret.push(' ');
            ret.push_str(&format_decimal_3(self.points[2].y));
        }
        ret
    }

    /// Splits at `t` (Java `split(t, left, right)`).
    #[must_use]
    pub fn split_at(&self, t: f64) -> (Self, Self) {
        let mut left_points: Vec<Point2d> = Vec::new();
        let mut right_points: Vec<Point2d> = Vec::new();
        BezierUtils::subdivide(&self.points, t, &mut left_points, &mut right_points);
        let left = Self::from_points(left_points.clone());
        right_points[0] = left_points[left_points.len() - 1];
        let right = Self::from_points(right_points);
        (left, right)
    }

    /// Splits at every `t` in order (Java
    /// `split(List<Double>)`).
    #[must_use]
    pub fn split_list(&self, t_list: &[f64]) -> Vec<Self> {
        let mut result: Vec<Self> = Vec::new();
        let mut prev_t = 0.0;
        let mut remaining = self.clone();
        for t in t_list {
            let local_t = (t - prev_t) / (1.0 - prev_t);
            let (left, right) = remaining.split_at(local_t);
            result.push(left);
            remaining = right;
            prev_t = *t;
        }
        result.push(remaining);
        result
    }

    /// Reversed edge (Java `reverse`).
    #[must_use]
    pub fn reverse(&self) -> Self {
        Self::from_points(self.rev_points.clone())
    }

    /// Rounds coordinates to integers (Java
    /// `round`).
    pub fn round(&mut self) {
        self.round_n(1.0);
    }

    /// Rounds coordinates to halves (Java
    /// `roundHalf`).
    pub fn round_half(&mut self) {
        self.round_n(2.0);
    }

    /// Rounds coordinates to `ROUND_VALUE`
    /// fractions (Java `roundX`).
    pub fn round_x(&mut self) {
        self.round_n(Self::ROUND_VALUE);
    }

    /// Rounds coordinates to `1/n` fractions
    /// (Java `roundN`).
    pub fn round_n(&mut self, n: f64) {
        for pt in &mut self.points {
            pt.x = java_round(pt.x * n) / n;
            pt.y = java_round(pt.y * n) / n;
        }
        self.calc_params();
    }

    /// Java `hashCode` chain.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 7;
        hash = 41_i32.wrapping_mul(hash).wrapping_add(self.hash);
        hash
    }

    /// Reverse-equality test (Java
    /// `equalsReverse`).
    #[must_use]
    pub fn equals_reverse(&self, other: &Self) -> bool {
        if self.hash != other.rev_hash {
            return false;
        }
        if other.points.len() != self.points.len() {
            return false;
        }
        for i in 0..self.points.len() {
            if self.points[i] != other.points[other.points.len() - 1 - i] {
                return false;
            }
        }
        true
    }

    /// Shrinks a collinear quadratic to a line
    /// when the control point lies between the
    /// endpoints (Java `shrinkToLine`).
    pub fn shrink_to_line(&mut self) {
        if self.points.len() == 3 {
            let det = (self.points[1].x - self.points[0].x) * (self.points[2].y - self.points[0].y)
                - (self.points[1].y - self.points[0].y) * (self.points[2].x - self.points[0].x);
            if det == 0.0 {
                let start = self.points[0];
                let control = self.points[1];
                let end = self.points[2];
                if control.x < start.x.min(end.x)
                    || control.x > start.x.max(end.x)
                    || control.y < start.y.min(end.y)
                    || control.y > start.y.max(end.y)
                {
                    return;
                }
                self.points.remove(1);
                self.rev_points.remove(1);
                self.calc_params();
            }
        }
    }
}

impl PartialEq for BezierEdge {
    fn eq(&self, other: &Self) -> bool {
        if self.hash != other.hash {
            return false;
        }
        self.points == other.points
    }
}

impl std::fmt::Display for BezierEdge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_debug_string())
    }
}
