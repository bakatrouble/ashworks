// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shape-tween easing recovery (Java
//! `EasingDetector`, `EasingDetector.java:27-79`).
//! No callers exist upstream today (dead code
//! in FFDec); ported for census completeness
//! with analytic quadratic-Bezier intersections
//! instead of `BezierEdge.getIntersections`.

/// Frame percent -> tween ratio (Java
/// `framePercentToRatio`): quadratic Bezier
/// `(0,0) (50, 65535/2 + ease*65535/100/2)
/// (100,65535)` intersected with the vertical
/// line `x = framePercent` (x is linear in t).
#[must_use]
pub fn frame_percent_to_ratio(frame_percent: f64, ease: i32) -> f64 {
    let t = frame_percent / 100.0;
    let control_y = 65535.0 / 2.0 + f64::from(ease) * 65535.0 / 100.0 / 2.0;
    let u = 1.0 - t;
    2.0 * u * t * control_y + t * t * 65535.0
}

/// Tween ratio -> frame percent (Java
/// `ratioToFramePercent`): quadratic Bezier
/// `(0,0) (50, 50 + ease/2) (100,65535)`
/// intersected with the horizontal line
/// `y = ratio` (smallest root in [0,1]).
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    reason = "root selection mirrors BezierEdge first-intersection order"
)]
pub fn ratio_to_frame_percent(ratio: f64, ease: i32) -> f64 {
    let control_y = 50.0 + f64::from(ease) / 2.0;
    // y(t) = 2*control_y*t + (65535 - 2*control_y)*t^2.
    let a = 65535.0 - 2.0 * control_y;
    let b = 2.0 * control_y;
    let c = -ratio;
    let roots = if a.abs() < 1e-12 {
        if b.abs() < 1e-12 {
            Vec::new()
        } else {
            vec![-c / b]
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            Vec::new()
        } else {
            let sq = disc.sqrt();
            vec![(-b + sq) / (2.0 * a), (-b - sq) / (2.0 * a)]
        }
    };
    let t = roots
        .into_iter()
        .filter(|t| (0.0..=1.0).contains(t))
        .min_by(f64::total_cmp)
        .unwrap_or(0.0);
    t * 100.0
}

/// Recover integer ease from shape ratios
/// (Java `getEaseFromShapeRatios`): scan ease
/// from 100 down until every predicted ratio
/// is within (-5, 5) twips-ratio units.
#[must_use]
pub fn get_ease_from_shape_ratios(ratios: &mut Vec<i32>) -> Option<i32> {
    if ratios.is_empty() {
        return None;
    }
    if ratios[0] != 0 {
        ratios.insert(0, 0);
    }
    if ratios.last().copied() != Some(65535) {
        ratios.push(65535);
    }
    let mut ease = 100_i32;
    loop {
        let mut min_dist = f64::MAX;
        let mut max_dist = f64::MIN;
        for (f, tween_pct) in ratios.iter().enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "sample positions as f64")]
            let frame_pct = f as f64 * 100.0 / (ratios.len() - 1) as f64;
            let should = frame_percent_to_ratio(frame_pct, ease).round();
            let dist = should - f64::from(*tween_pct);
            if dist > max_dist {
                max_dist = dist;
            }
            if dist < min_dist {
                min_dist = dist;
            }
        }
        if min_dist > -5.0 && max_dist < 5.0 {
            return Some(ease);
        }
        if ease == -100 {
            return None;
        }
        ease -= 1;
    }
}
