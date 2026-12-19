// SPDX-License-Identifier: LGPL-3.0-or-later
//! `java.awt.geom.Point2D.Double` /
//! `Rectangle2D.Double` adapters for the
//! `flash/math` port (Java AWT geometry types
//! have no Rust equivalent in the shared crates;
//! this pair is the decompiler-internal stand-in
//! the math ports operate on).

use std::hash::{Hash, Hasher};

/// 2D point with double coordinates (Java
/// `Point2D.Double`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Point2d {
    /// X coordinate (Java `x`).
    pub x: f64,
    /// Y coordinate (Java `y`).
    pub y: f64,
}

impl Point2d {
    /// New point (Java `Point2D.Double(x, y)`).
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Squared distance to `other` (Java
    /// `distanceSq`).
    #[must_use]
    pub fn distance_sq(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    /// Distance to `other` (Java `distance`).
    #[must_use]
    pub fn distance(&self, other: &Self) -> f64 {
        self.distance_sq(other).sqrt()
    }

    /// Java `Point2D.hashCode`.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java hashCode narrows long bits to int with wrap"
    )]
    pub fn java_hash_code(&self) -> i32 {
        let bits_x = self.x.to_bits();
        let mut hash = (bits_x ^ (bits_x >> 32)) as i32;
        let bits_y = self.y.to_bits();
        hash = 31_i32
            .wrapping_mul(hash)
            .wrapping_add((bits_y ^ (bits_y >> 32)) as i32);
        hash
    }
}

impl PartialEq for Point2d {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
}

impl Eq for Point2d {}

impl Hash for Point2d {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
    }
}

/// Java `Math.round(double)`: `floor(a + 0.5)`
/// (halves round toward positive infinity, unlike
/// Rust `f64::round`).
#[must_use]
pub fn java_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Java `(int) Math.round(v)` cast (saturating
/// cast in Rust; values reaching here are in
/// `i32` range by construction).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java (int) Math.round cast; value is integral after rounding"
)]
pub fn java_round_i32(value: f64) -> i32 {
    java_round(value) as i32
}

/// Axis-aligned rectangle (Java
/// `Rectangle2D.Double`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect2d {
    /// X of the origin corner (Java `x`).
    pub x: f64,
    /// Y of the origin corner (Java `y`).
    pub y: f64,
    /// Width (Java `width`).
    pub width: f64,
    /// Height (Java `height`).
    pub height: f64,
}

impl Rect2d {
    /// New rectangle (Java
    /// `Rectangle2D.Double(x, y, w, h)`).
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Minimum X (Java `getMinX`).
    #[must_use]
    pub const fn min_x(&self) -> f64 {
        self.x
    }

    /// Maximum X (Java `getMaxX`).
    #[must_use]
    pub const fn max_x(&self) -> f64 {
        self.x + self.width
    }

    /// Minimum Y (Java `getMinY`).
    #[must_use]
    pub const fn min_y(&self) -> f64 {
        self.y
    }

    /// Maximum Y (Java `getMaxY`).
    #[must_use]
    pub const fn max_y(&self) -> f64 {
        self.y + self.height
    }

    /// Width (Java `getWidth`).
    #[must_use]
    pub const fn width(&self) -> f64 {
        self.width
    }

    /// Height (Java `getHeight`).
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }
}
