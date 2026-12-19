// SPDX-License-Identifier: LGPL-3.0-or-later
//! Standard normalized easing curves (Java
//! `PresetEasing`, `PresetEasing.java:19-91`);
//! not Adobe TimeMap identifiers.

/// Easing curve family (Java
/// `PresetEasing.Family`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Quadratic.
    Quad,
    /// Cubic.
    Cubic,
    /// Quartic.
    Quart,
    /// Quintic.
    Quint,
    /// Sine.
    Sine,
    /// Circular.
    Circ,
    /// Exponential.
    Expo,
    /// Back (overshoot).
    Back,
    /// Bounce.
    Bounce,
    /// Elastic.
    Elastic,
}

/// All families in Java declaration order.
pub const FAMILIES: [Family; 10] = [
    Family::Quad,
    Family::Cubic,
    Family::Quart,
    Family::Quint,
    Family::Sine,
    Family::Circ,
    Family::Expo,
    Family::Back,
    Family::Bounce,
    Family::Elastic,
];

/// Progress at `t`; direction 0 = in, 1 = out,
/// 2 = in/out (Java `progress`).
#[must_use]
pub fn progress(family: Family, direction: i32, t: f64) -> f64 {
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    if direction == 1 {
        return 1.0 - ease_in(family, 1.0 - t, false);
    }
    if direction == 2 {
        return if t < 0.5 {
            ease_in(family, 2.0 * t, true) / 2.0
        } else {
            1.0 - ease_in(family, 2.0 - 2.0 * t, true) / 2.0
        };
    }
    ease_in(family, t, false)
}

#[expect(clippy::float_cmp, reason = "Java exact endpoint checks")]
fn ease_in(family: Family, t: f64, dual: bool) -> f64 {
    match family {
        Family::Quad => t * t,
        Family::Cubic => t * t * t,
        Family::Quart => t * t * t * t,
        Family::Quint => t * t * t * t * t,
        Family::Sine => 1.0 - (std::f64::consts::PI * t / 2.0).cos(),
        Family::Circ => 1.0 - (1.0 - t * t).max(0.0).sqrt(),
        Family::Expo => {
            if t == 0.0 {
                0.0
            } else {
                (10.0 * (t - 1.0)).exp2()
            }
        }
        Family::Back => {
            let overshoot = 1.70158 * (if dual { 1.525 } else { 1.0 });
            t * t * ((overshoot + 1.0) * t - overshoot)
        }
        Family::Bounce => 1.0 - bounce_out(1.0 - t),
        Family::Elastic => {
            if t == 0.0 || t == 1.0 {
                return t;
            }
            let period = if dual { 0.45 } else { 0.3 };
            -(10.0 * (t - 1.0)).exp2()
                * ((t - 1.0 - period / 4.0) * 2.0 * std::f64::consts::PI / period).sin()
        }
    }
}

fn bounce_out(t: f64) -> f64 {
    if t < 4.0 / 11.0 {
        return 121.0 / 16.0 * t * t;
    }
    if t < 8.0 / 11.0 {
        let u = t - 6.0 / 11.0;
        return 121.0 / 16.0 * u * u + 0.75;
    }
    if t < 10.0 / 11.0 {
        let u = t - 9.0 / 11.0;
        return 121.0 / 16.0 * u * u + 0.9375;
    }
    let u = t - 21.0 / 22.0;
    121.0 / 16.0 * u * u + 0.984_375
}
