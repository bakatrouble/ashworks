// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tiny fill-loop removal split from
//! `shape_fixer.rs` (Java `ShapeFixer`
//! `removeTinyFillLoops`/`isTinyFillLoop`).

use std::collections::HashMap;

use crate::flash::math::bezier_edge::BezierEdge;
use crate::flash::math::point2d::Point2d;

fn is_tiny_fill_loop(first: &BezierEdge, second: &BezierEdge, maximum_span: f64) -> bool {
    let start = first.get_begin_point();
    let end = first.get_end_point();
    if start != second.get_end_point() || end != second.get_begin_point() {
        return false;
    }
    let span_squared = maximum_span * maximum_span;
    let chord_squared = start.distance_sq(end);
    if chord_squared == 0.0 || chord_squared > span_squared {
        return false;
    }
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let mut control_offset = 0.0;
    for (index, edge) in [first, second].iter().enumerate() {
        if edge.points.len() == 3 {
            let control = &edge.points[1];
            if control.distance_sq(start) > span_squared || control.distance_sq(end) > span_squared
            {
                return false;
            }
            let offset = dx * (control.y - start.y) - dy * (control.x - start.x);
            control_offset += if index == 0 { offset } else { -offset };
        }
    }
    control_offset * control_offset < 4.0 * chord_squared
}

pub(super) fn remove_tiny_fill_loops(contours: &mut [Vec<BezierEdge>], maximum_span: f64) {
    let mut visits: HashMap<Point2d, i32> = HashMap::new();
    for contour in contours.iter() {
        for edge in contour {
            *visits.entry(*edge.get_begin_point()).or_insert(0) += 1;
        }
    }
    for contour in contours.iter_mut() {
        if contour.len() == 2
            && contour
                .iter()
                .all(|edge| visits.get(edge.get_begin_point()).copied().unwrap_or(0) <= 1)
        {
            continue;
        }
        let mut cleaned: Vec<BezierEdge> = Vec::with_capacity(contour.len());
        for edge in contour.iter() {
            if cleaned
                .last()
                .is_some_and(|last| is_tiny_fill_loop(last, edge, maximum_span))
            {
                cleaned.pop();
                continue;
            }
            cleaned.push(edge.clone());
        }
        while cleaned.len() > 2 {
            let (first, last) = (cleaned.first().cloned(), cleaned.last().cloned());
            let (Some(first), Some(last)) = (first, last) else {
                break;
            };
            if is_tiny_fill_loop(&last, &first, maximum_span) {
                cleaned.pop();
                cleaned.remove(0);
            } else {
                break;
            }
        }
        *contour = cleaned;
    }
}
