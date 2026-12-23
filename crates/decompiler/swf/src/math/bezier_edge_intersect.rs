// SPDX-License-Identifier: LGPL-3.0-or-later
//! `BezierEdge` intersection/length methods
//! split from `bezier_edge.rs` (Java
//! `getIntersections`/`intersects`/`length`).

use super::bezier_edge::BezierEdge;
use super::bezier_utils::BezierUtils;
use super::intersections::Intersections;
use super::point2d::Point2d;

/// Arguments for [`intersects_subdiv`].
struct IntersectsSubdivInputs<'a> {
    pub b2: &'a BezierEdge,
    pub start1: f64,
    pub end1: f64,
    pub start2: f64,
    pub end2: f64,
    pub t1_ref: &'a mut Vec<f64>,
    pub t2_ref: &'a mut Vec<f64>,
    pub inter_points: &'a mut Vec<Point2d>,
}

impl BezierEdge {
    /// Intersection points with `b2` (Java
    /// `getIntersections`).
    #[must_use]
    pub fn get_intersections(&self, b2: &Self) -> Vec<Point2d> {
        if !Intersections::rect_intersection(&self.bbox(), &b2.bbox()) {
            return Vec::new();
        }
        if self.points.len() == 2 {
            if b2.points.len() == 2 {
                Intersections::intersect_line_line(
                    &self.points[0],
                    &self.points[1],
                    &b2.points[0],
                    &b2.points[1],
                    true,
                )
            } else {
                Intersections::intersect_bezier2_line(
                    &b2.points[0],
                    &b2.points[1],
                    &b2.points[2],
                    &self.points[0],
                    &self.points[1],
                )
            }
        } else if b2.points.len() == 2 {
            Intersections::intersect_bezier2_line(
                &self.points[0],
                &self.points[1],
                &self.points[2],
                &b2.points[0],
                &b2.points[1],
            )
        } else {
            Intersections::intersect_bezier2_bezier2(
                &self.points[0],
                &self.points[1],
                &self.points[2],
                &b2.points[0],
                &b2.points[1],
                &b2.points[2],
            )
        }
    }

    /// Intersection parameters (Java
    /// `intersects`): fills `(t1, t2, points)`
    /// and returns whether any intersection
    /// exists.
    pub fn intersects(
        &self,
        b2: &Self,
        t1_ref: &mut Vec<f64>,
        t2_ref: &mut Vec<f64>,
        int_points: &mut Vec<Point2d>,
    ) -> bool {
        let inter = self.get_intersections(b2);
        for p in &inter {
            let p1 = &self.points[0];
            let p3 = &self.points[self.points.len() - 1];
            let mid = if self.points.len() == 3 {
                self.points[1]
            } else {
                Point2d::new(f64::midpoint(p1.x, p3.x), f64::midpoint(p1.y, p3.y))
            };
            t1_ref.push(BezierUtils::closest_point_to_bezier(*p, *p1, mid, *p3));
            let q1 = &b2.points[0];
            let q3 = &b2.points[b2.points.len() - 1];
            let qmid = if b2.points.len() == 3 {
                b2.points[1]
            } else {
                Point2d::new(f64::midpoint(q1.x, q3.x), f64::midpoint(q1.y, q3.y))
            };
            t2_ref.push(BezierUtils::closest_point_to_bezier(*p, *q1, qmid, *q3));
        }
        int_points.extend(inter.iter().copied());
        !inter.is_empty()
    }

    /// Aggregated intersection parameters (Java
    /// `intersectsOld`; the stderr debug prints
    /// are dropped).
    pub fn legacy_intersects(
        &self,
        b2: &Self,
        t1_ref: &mut Vec<f64>,
        t2_ref: &mut Vec<f64>,
    ) -> bool {
        let mut inter_points: Vec<Point2d> = Vec::new();
        let mut t1_all: Vec<f64> = Vec::new();
        let mut t2_all: Vec<f64> = Vec::new();
        let ret = self.intersects_subdiv(IntersectsSubdivInputs {
            b2,
            start1: 0.0,
            end1: 1.0,
            start2: 0.0,
            end2: 1.0,
            t1_ref: &mut t1_all,
            t2_ref: &mut t2_all,
            inter_points: &mut inter_points,
        });
        let mut last = Point2d::new(f64::MAX, f64::MAX);
        let mut num_same = 0_i32;
        let mut sum_t1 = 0.0;
        let mut sum_t2 = 0.0;
        for i in 0..inter_points.len() {
            let dist = inter_points[i].distance(&last);
            if dist <= 5.0 {
                num_same += 1;
                sum_t1 += t1_all[i];
                sum_t2 += t2_all[i];
                last = inter_points[i];
            } else {
                if num_same > 0 {
                    let n = f64::from(num_same);
                    t1_ref.push(sum_t1 / n);
                    t2_ref.push(sum_t2 / n);
                }
                num_same = 1;
                last = inter_points[i];
                sum_t1 = t1_all[i];
                sum_t2 = t2_all[i];
            }
        }
        if num_same > 0 {
            let n = f64::from(num_same);
            t1_ref.push(sum_t1 / n);
            t2_ref.push(sum_t2 / n);
        }
        ret
    }

    fn intersects_subdiv(&self, args: IntersectsSubdivInputs) -> bool {
        let IntersectsSubdivInputs {
            b2,
            start1,
            end1,
            start2,
            end2,
            t1_ref,
            t2_ref,
            inter_points,
        } = args;
        let threshold = Self::MIN_SIZE * 2.0;
        if !Self::rect_intersection(&self.bbox(), &b2.bbox()) {
            return false;
        }
        let sum_areas = self.area() + b2.area();
        if sum_areas.total_cmp(&threshold) != std::cmp::Ordering::Greater {
            let t1 = f64::midpoint(start1, end1);
            let t2 = f64::midpoint(start2, end2);
            inter_points.push(*self.get_begin_point());
            t1_ref.push(t1);
            t2_ref.push(t2);
            return true;
        }
        let mut first_left_points: Vec<Point2d> = Vec::new();
        let mut first_right_points: Vec<Point2d> = Vec::new();
        BezierUtils::subdivide(
            &self.points,
            0.5,
            &mut first_left_points,
            &mut first_right_points,
        );
        let mut second_left_points: Vec<Point2d> = Vec::new();
        let mut second_right_points: Vec<Point2d> = Vec::new();
        BezierUtils::subdivide(
            &b2.points,
            0.5,
            &mut second_left_points,
            &mut second_right_points,
        );
        let first_left = Self::from_points(first_left_points);
        let first_right = Self::from_points(first_right_points);
        let second_left = Self::from_points(second_left_points);
        let second_right = Self::from_points(second_right_points);
        let half1 = start1 + (end1 - start1) / 2.0;
        let half2 = start2 + (end2 - start2) / 2.0;
        let mut ok = false;
        if first_left.intersects_subdiv(IntersectsSubdivInputs {
            b2: &second_left,
            start1,
            end1: half1,
            start2,
            end2: half2,
            t1_ref,
            t2_ref,
            inter_points,
        }) {
            ok = true;
        }
        if first_left.intersects_subdiv(IntersectsSubdivInputs {
            b2: &second_right,
            start1,
            end1: half1,
            start2: half2,
            end2,
            t1_ref,
            t2_ref,
            inter_points,
        }) {
            ok = true;
        }
        if first_right.intersects_subdiv(IntersectsSubdivInputs {
            b2: &second_left,
            start1: half1,
            end1,
            start2,
            end2: half2,
            t1_ref,
            t2_ref,
            inter_points,
        }) {
            ok = true;
        }
        if first_right.intersects_subdiv(IntersectsSubdivInputs {
            b2: &second_right,
            start1: half1,
            end1,
            start2: half2,
            end2,
            t1_ref,
            t2_ref,
            inter_points,
        }) {
            ok = true;
        }
        ok
    }

    /// Approximate length by subdivision (Java
    /// `length`).
    #[must_use]
    pub fn length(&self) -> f64 {
        let mut distance = 0.0;
        let epsilon = 1.0;
        let mut parts: Vec<BezierEdge> = vec![self.clone()];
        while let Some(curve) = parts.pop() {
            let d = curve.points[0].distance(&curve.points[curve.points.len() - 1]);
            if d < epsilon {
                distance += d;
            } else {
                let (left, right) = curve.split_at(0.5);
                parts.push(left);
                parts.push(right);
            }
        }
        distance
    }
}
