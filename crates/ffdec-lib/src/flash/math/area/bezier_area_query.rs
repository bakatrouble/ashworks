// SPDX-License-Identifier: LGPL-3.0-or-later
//! Predicate/containment queries split from
//! `bezier_area.rs` (Java `BezierArea`
//! isPolygonal/isRectangular/isSingular/
//! contains/intersects).

#![expect(
    clippy::float_cmp,
    reason = "values at these sites are exact doubles; comparison is by exact value"
)]
#![expect(
    clippy::many_single_char_names,
    reason = "Java parameter names (x, y, w, h) preserved"
)]

use super::bezier_area::BezierArea;
use super::crossings::Crossings;

impl BezierArea {
    /// All-line geometry (Java `isPolygonal`).
    #[must_use]
    pub fn is_polygonal(&self) -> bool {
        self.curves.iter().all(|c| c.get_order() <= 1)
    }

    /// Rectangular geometry (Java
    /// `isRectangular`; sizes 1-2 panic via
    /// indexing exactly like the Java
    /// `IndexOutOfBoundsException`).
    #[must_use]
    pub fn is_rectangular(&self) -> bool {
        let size = self.curves.len();
        if size == 0 {
            return true;
        }
        if size > 3 {
            return false;
        }
        let c1 = &self.curves[1];
        let c2 = &self.curves[2];
        if c1.get_order() != 1 || c2.get_order() != 1 {
            return false;
        }
        if c1.get_x_top() != c1.get_x_bot() || c2.get_x_top() != c2.get_x_bot() {
            return false;
        }
        if c1.get_y_top() != c2.get_y_top() || c1.get_y_bot() != c2.get_y_bot() {
            return false;
        }
        true
    }

    /// Single subpath (Java `isSingular`).
    #[must_use]
    pub fn is_singular(&self) -> bool {
        if self.curves.len() < 3 {
            return true;
        }
        self.curves.iter().skip(1).all(|c| c.get_order() != 0)
    }

    /// Point containment (Java `contains(x,y)`).
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let bounds = self.get_cached_bounds();
        if !(x >= bounds.x
            && x < bounds.x + bounds.width
            && y >= bounds.y
            && y < bounds.y + bounds.height)
        {
            return false;
        }
        let mut crossings = 0_i32;
        for c in &self.curves {
            crossings += c.crossings_for(x, y);
        }
        crossings & 1 == 1
    }

    /// Rect containment (Java
    /// `contains(x,y,w,h)`).
    #[must_use]
    pub fn contains_rect(&self, x: f64, y: f64, w: f64, h: f64) -> bool {
        if w < 0.0 || h < 0.0 {
            return false;
        }
        let bounds = self.get_cached_bounds();
        if !(x >= bounds.x
            && x + w <= bounds.x + bounds.width
            && y >= bounds.y
            && y + h <= bounds.y + bounds.height)
        {
            return false;
        }
        match Crossings::find_crossings(&self.curves, x, y, x + w, y + h) {
            Some(c) => c.covers(y, y + h),
            None => false,
        }
    }

    /// Rect intersection (Java
    /// `intersects(x,y,w,h)`).
    #[must_use]
    pub fn intersects_rect(&self, x: f64, y: f64, w: f64, h: f64) -> bool {
        if w < 0.0 || h < 0.0 {
            return false;
        }
        let bounds = self.get_cached_bounds();
        if !(x + w > bounds.x
            && x < bounds.x + bounds.width
            && y + h > bounds.y
            && y < bounds.y + bounds.height)
        {
            return false;
        }
        match Crossings::find_crossings(&self.curves, x, y, x + w, y + h) {
            Some(c) => c.is_empty(),
            None => true,
        }
    }
}
