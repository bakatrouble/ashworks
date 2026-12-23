// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.exporters.commonshape.Point`
//! (Point.java:21-61).

use std::fmt;

/// 2D point with double coordinates (Java `Point`).
#[derive(Debug, Clone, Copy)]
pub struct Point {
    /// X coordinate (Java `x`).
    pub x: f64,
    /// Y coordinate (Java `y`).
    pub y: f64,
}

impl Point {
    /// New point (Java `(double, double)` constructor).
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Euclidean distance (Java `distanceTo`, Point.java:52-56).
    #[must_use]
    pub fn distance_to(&self, other: &Point) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    /// Java `hashCode` (Point.java:36-41).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut bits = self.x.to_bits();
        bits ^= self.y.to_bits().wrapping_mul(31);
        let folded =
            u32::try_from(bits & 0xFFFF_FFFF).unwrap_or(0) ^ u32::try_from(bits >> 32).unwrap_or(0);
        i32::from_le_bytes(folded.to_le_bytes())
    }
}

impl PartialEq for Point {
    /// Java `equals` (Point.java:44-49): component `==`.
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
}

impl fmt::Display for Point {
    /// Java `toString` (`[x,y]`, Point.java:59-61);
    /// doubles via the SVG helpers' Java formatting.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{},{}]",
            super::super::shape::svg_formatting::java_double(self.x),
            super::super::shape::svg_formatting::java_double(self.y)
        )
    }
}
