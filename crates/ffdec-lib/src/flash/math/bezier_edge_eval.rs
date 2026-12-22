// SPDX-License-Identifier: LGPL-3.0-or-later
//! `BezierEdge` evaluation helpers split from
//! `bezier_edge.rs` (Java `findXCriticalT`,
//! `yAt`, `quadraticBBox`, `evalQuad`, `quad`).

use super::bezier_edge::BezierEdge;
use super::point2d::{Point2d, Rect2d};

fn quad(p0: f64, p1: f64, p2: f64, time_param: f64) -> f64 {
    let u_input = 1.0 - time_param;
    u_input * u_input * p0 + 2.0 * u_input * time_param * p1 + time_param * time_param * p2
}

fn eval_quad(p0: &Point2d, p1: &Point2d, p2: &Point2d, time_param: f64) -> Point2d {
    Point2d::new(
        quad(p0.x, p1.x, p2.x, time_param),
        quad(p0.y, p1.y, p2.y, time_param),
    )
}

/// Quadratic Bezier bounding box including
/// interior extrema (Java `quadraticBBox`).
#[must_use]
pub fn quadratic_bbox(p0: &Point2d, p1: &Point2d, p2: &Point2d) -> Rect2d {
    let mut candidates: Vec<f64> = vec![0.0, 1.0];
    let denom_x = p0.x - 2.0 * p1.x + p2.x;
    let denom_y = p0.y - 2.0 * p1.y + p2.y;
    let eps = 1e-12;
    if denom_x.abs() > eps {
        let tx = (p0.x - p1.x) / denom_x;
        if tx > 0.0 && tx < 1.0 {
            candidates.push(tx);
        }
    }
    if denom_y.abs() > eps {
        let ty = (p0.y - p1.y) / denom_y;
        if ty > 0.0 && ty < 1.0 {
            candidates.push(ty);
        }
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for time_param in candidates {
        let tt = time_param.clamp(0.0, 1.0);
        let pt = eval_quad(p0, p1, p2, tt);
        if pt.x < min_x {
            min_x = pt.x;
        }
        if pt.y < min_y {
            min_y = pt.y;
        }
        if pt.x > max_x {
            max_x = pt.x;
        }
        if pt.y > max_y {
            max_y = pt.y;
        }
    }
    Rect2d::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

impl BezierEdge {
    /// X-extremum parameter strictly inside
    /// `(0,1)` when the curve is not x-monotone
    /// (Java `findXCriticalT`).
    #[must_use]
    pub fn find_x_critical_t(&self) -> Option<f64> {
        let eps = 1e-12;
        if self.points.len() < 3 {
            return None;
        }
        let alpha = self.points[2].x - 2.0 * self.points[1].x + self.points[0].x;
        let beta = self.points[1].x - self.points[0].x;
        if alpha.abs() < eps {
            return None;
        }
        let time_param = -beta / alpha;
        if time_param > eps && time_param < 1.0 - eps {
            return Some(time_param);
        }
        None
    }

    /// Y at a given X (Java `yAt`).
    #[must_use]
    pub fn y_at(&self, horizontal_pos: f64) -> f64 {
        let eps = 1e-12;
        if self.points.len() == 2 {
            let (x0, y0) = (self.points[0].x, self.points[0].y);
            let (x1, y1) = (self.points[1].x, self.points[1].y);
            let dx = x1 - x0;
            if dx.abs() < eps {
                return f64::midpoint(y0, y1);
            }
            let time_param = ((horizontal_pos - x0) / dx).clamp(0.0, 1.0);
            return y0 + time_param * (y1 - y0);
        }
        let time_param = quad_t_for_x(&self.points, horizontal_pos).clamp(0.0, 1.0);
        quad(
            self.points[0].y,
            self.points[1].y,
            self.points[2].y,
            time_param,
        )
    }
}

fn quad_t_for_x(points: &[Point2d], horizontal_pos: f64) -> f64 {
    let eps = 1e-12;
    let alpha = points[0].x - 2.0 * points[1].x + points[2].x;
    let beta = 2.0 * (points[1].x - points[0].x);
    let gamma = points[0].x - horizontal_pos;
    if alpha.abs() < eps {
        return if beta.abs() < eps { 0.5 } else { -gamma / beta };
    }
    let mut disc = beta * beta - 4.0 * alpha * gamma;
    if disc < 0.0 && disc > -1e-14 {
        disc = 0.0;
    }
    if disc < 0.0 {
        return 0.5;
    }
    let sqrt_d = disc.sqrt();
    let quad_val = -0.5 * (beta + sqrt_d.copysign(beta));
    let t1 = quad_val / alpha;
    let t2 = if quad_val.abs() < eps {
        t1
    } else {
        gamma / quad_val
    };
    let t1_in = t1 > -1e-9 && t1 < 1.0 + 1e-9;
    let t2_in = t2 > -1e-9 && t2 < 1.0 + 1e-9;
    if t1_in && !t2_in {
        return t1;
    }
    if !t1_in && t2_in {
        return t2;
    }
    if t1_in && t2_in {
        return if (t1 - 0.5).abs() < (t2 - 0.5).abs() {
            t1
        } else {
            t2
        };
    }
    let c1 = t1.clamp(0.0, 1.0);
    let c2 = t2.clamp(0.0, 1.0);
    let xv1 = quad(points[0].x, points[1].x, points[2].x, c1);
    let xv2 = quad(points[0].x, points[1].x, points[2].x, c2);
    if (xv1 - horizontal_pos).abs() <= (xv2 - horizontal_pos).abs() {
        c1
    } else {
        c2
    }
}

/// Java `DecimalFormat("0.###")` rendering
/// (half-even rounding to 3 decimals, trailing
/// zeros trimmed).
pub(super) fn format_decimal_3(value: f64) -> String {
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
#[expect(
    clippy::float_cmp,
    reason = "integral-value check for Double.toString rendering"
)]
pub(super) fn java_double_to_string(value: f64) -> String {
    if value.is_finite() && value == value.trunc() && value.abs() < 1e7 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}
