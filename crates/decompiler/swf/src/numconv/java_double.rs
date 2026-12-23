// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `Double.toString` rendering (integral values print
//! `1.0`): shared leaf helper for SVG/matrix formatting.

/// Java `Double.toString` approximation (integral values
/// print `1.0`).
#[must_use]
pub fn java_double(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1.0e15 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

/// Java `Float.toString` rendering via [`java_double`].
#[must_use]
pub fn java_f32(v: f32) -> String {
    java_double(f64::from(v))
}
