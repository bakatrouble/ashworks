// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.exporters.commonshape.ExportRectangle`
//! (ExportRectangle.java:27-143). The
//! `java.awt.geom.Rectangle2D` constructor is
//! deferred with AWT (no port equivalent).

use crate::flash::types::rect::Rect;

use super::point::Point;

/// Axis-aligned export rectangle (Java
/// `ExportRectangle`).
#[derive(Debug, Clone, Copy)]
pub struct ExportRectangle {
    /// Left edge (Java `xMin`).
    pub x_min: f64,
    /// Top edge (Java `yMin`).
    pub y_min: f64,
    /// Right edge (Java `xMax`).
    pub x_max: f64,
    /// Bottom edge (Java `yMax`).
    pub y_max: f64,
}

impl ExportRectangle {
    /// New rectangle (Java `(double, double, double, double)`).
    #[must_use]
    pub const fn new(x_min: f64, y_min: f64, x_max: f64, y_max: f64) -> Self {
        Self {
            x_min,
            y_min,
            x_max,
            y_max,
        }
    }

    /// From an SWF RECT (Java `(RECT)` constructor:
    /// twip coordinates widened to double).
    #[must_use]
    pub fn from_rect(rect: &Rect) -> Self {
        Self {
            x_min: f64::from(rect.x_min),
            y_min: f64::from(rect.y_min),
            x_max: f64::from(rect.x_max),
            y_max: f64::from(rect.y_max),
        }
    }

    /// Width (Java `getWidth`).
    #[must_use]
    pub const fn get_width(&self) -> f64 {
        self.x_max - self.x_min
    }

    /// Height (Java `getHeight`).
    #[must_use]
    pub const fn get_height(&self) -> f64 {
        self.y_max - self.y_min
    }

    /// Contains a point, inclusive (Java
    /// `contains(Point)`, ExportRectangle.java:75-81).
    #[must_use]
    pub const fn contains_point(&self, point: &Point) -> bool {
        self.x_min <= point.x
            && self.x_max >= point.x
            && self.y_min <= point.y
            && self.y_max >= point.y
    }

    /// Java `hashCode` (ExportRectangle.java:95-101).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut bits = self.x_min.to_bits();
        bits = bits.wrapping_add(self.y_min.to_bits().wrapping_mul(37));
        bits = bits.wrapping_add(self.x_max.to_bits().wrapping_mul(43));
        bits = bits.wrapping_add(self.y_max.to_bits().wrapping_mul(47));
        let folded =
            u32::try_from(bits & 0xFFFF_FFFF).unwrap_or(0) ^ u32::try_from(bits >> 32).unwrap_or(0);
        i32::from_le_bytes(folded.to_le_bytes())
    }
}

impl PartialEq for ExportRectangle {
    /// Java `equals` (ExportRectangle.java:104-112).
    fn eq(&self, other: &Self) -> bool {
        self.x_min == other.x_min
            && self.y_min == other.y_min
            && self.x_max == other.x_max
            && self.y_max == other.y_max
    }
}
