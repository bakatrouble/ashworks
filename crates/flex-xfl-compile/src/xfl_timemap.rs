//! TimeMap validity + progress formulas for
//! motion-object evaluation (FFDec
//! `NativeTimeMap.java` port): polynomial branch,
//! strength-blended basis, Spring/Bounce waves.

use flex_xfl::TimeMap;

pub(crate) fn time_map_supported(map: &TimeMap) -> bool {
    if !(-100..=100).contains(&map.strength) {
        return false;
    }
    match map.type_name.as_str() {
        "Quadratic" | "DualQuadratic" | "Cubic" | "Quartic" | "Quintic" | "DualCubic"
        | "DualQuartic" | "DualQuintic" => true,
        // Wave validity (NativeTimeMap ctor).
        "Spring" => map.strength > 0,
        "Bounce" | "BounceIn" => map.strength > 0 && map.intervals > 0,
        _ => false,
    }
}

/// `NativeTimeMap.progress` formulas (polynomial branch
/// for power>=3, strength-blended basis otherwise).
#[expect(
    clippy::cast_possible_truncation,
    reason = "interval widths are small authored counts"
)]
pub(crate) fn time_map_progress(map: &TimeMap, t: f64) -> f64 {
    let strength = f64::from(map.strength);
    // Wave easings (NativeTimeMap.java:70-102).
    if map.type_name == "Spring" {
        let first = 0.4 / strength;
        if t <= first {
            return (std::f64::consts::PI * t / (2.0 * first)).sin();
        }
        let u = 2.0 * strength * (t - first) / (1.0 - first);
        return 0.7 + 0.3 * (-u / 2.0).exp() * (std::f64::consts::PI * u).cos();
    }
    if matches!(map.type_name.as_str(), "Bounce" | "BounceIn") {
        let bounce_in = map.type_name == "BounceIn";
        let intervals = map.intervals;
        let harmonic: f64 = (1..=map.strength).map(|j| 1.0 / f64::from(j)).sum();
        let frame = t * f64::from(intervals);
        let mut start = 0i32;
        for j in 1..=map.strength {
            let width = (f64::from(intervals) / (f64::from(j) * harmonic)).round() as i32;
            let width = width.min(intervals - start);
            if width <= 0 {
                break;
            }
            if frame <= f64::from(start + width) + 1e-9 {
                let u = ((frame - f64::from(start)) / f64::from(width)).clamp(0.0, 1.0);
                if bounce_in && j == 1 {
                    return u * u;
                }
                let parabola = (1.0 - f64::from(j)).exp() * 4.0 * u * (1.0 - u);
                return if bounce_in { 1.0 - parabola } else { parabola };
            }
            start += width;
        }
        return if bounce_in { 1.0 } else { 0.0 };
    }
    let strength = strength / 100.0;
    let (power, dual) = match map.type_name.as_str() {
        "Cubic" => (3, false),
        "Quartic" => (4, false),
        "Quintic" => (5, false),
        "DualCubic" => (3, true),
        "DualQuartic" => (4, true),
        "DualQuintic" => (5, true),
        _ => (0, false),
    };
    if power >= 3 {
        let q = if dual {
            if t <= 0.5 {
                0.5 * (1.0 - (1.0 - 2.0 * t).powi(power))
            } else {
                f64::midpoint(1.0, (2.0 * t - 1.0).powi(power))
            }
        } else {
            1.0 - (1.0 - t).powi(power)
        };
        return t + strength * (q - t);
    }
    let basis = if map.type_name == "Quadratic" {
        t * (1.0 - t)
    } else {
        (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t)
    };
    t + strength * basis
}
