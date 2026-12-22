// SPDX-License-Identifier: LGPL-3.0-or-later
//! Predicate/containment queries split from
//! `bezier_area.rs` (Java `BezierArea`
//! isPolygonal/isRectangular/isSingular/
//! contains/intersects).

#![expect(
    clippy::float_cmp,
    reason = "endpoint coordinates copied between curves are compared for exact identity in area queries"
)]

use super::bezier_area::BezierArea;
use super::crossings::Crossings;

impl BezierArea {
    /// All-line geometry (Java `isPolygonal`).
    #[must_use]
    pub fn is_polygonal(&self) -> bool {
        self.curves.iter().all(|gamma| gamma.get_order() <= 1)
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
        self.curves
            .iter()
            .skip(1)
            .all(|gamma| gamma.get_order() != 0)
    }

    /// Point containment (Java `contains(x,y)`).
    #[must_use]
    pub fn contains(&self, horizontal_pos: f64, vertical_pos: f64) -> bool {
        let bounds = self.get_cached_bounds();
        if !(horizontal_pos >= bounds.x
            && horizontal_pos < bounds.x + bounds.width
            && vertical_pos >= bounds.y
            && vertical_pos < bounds.y + bounds.height)
        {
            return false;
        }
        let mut crossings = 0_i32;
        for gamma in &self.curves {
            crossings += gamma.crossings_for(horizontal_pos, vertical_pos);
        }
        crossings & 1 == 1
    }

    /// Rect containment (Java
    /// `contains(x,y,w,h)`).
    #[must_use]
    pub fn contains_rect(
        &self,
        horizontal_pos: f64,
        vertical_pos: f64,
        weight_val: f64,
        height: f64,
    ) -> bool {
        if weight_val < 0.0 || height < 0.0 {
            return false;
        }
        let bounds = self.get_cached_bounds();
        if !(horizontal_pos >= bounds.x
            && horizontal_pos + weight_val <= bounds.x + bounds.width
            && vertical_pos >= bounds.y
            && vertical_pos + height <= bounds.y + bounds.height)
        {
            return false;
        }
        match Crossings::find_crossings(
            &self.curves,
            horizontal_pos,
            vertical_pos,
            horizontal_pos + weight_val,
            vertical_pos + height,
        ) {
            Some(gamma) => gamma.covers(vertical_pos, vertical_pos + height),
            None => false,
        }
    }

    /// Rect intersection (Java
    /// `intersects(x,y,w,h)`).
    #[must_use]
    pub fn intersects_rect(
        &self,
        horizontal_pos: f64,
        vertical_pos: f64,
        weight_val: f64,
        height: f64,
    ) -> bool {
        if weight_val < 0.0 || height < 0.0 {
            return false;
        }
        let bounds = self.get_cached_bounds();
        if !(horizontal_pos + weight_val > bounds.x
            && horizontal_pos < bounds.x + bounds.width
            && vertical_pos + height > bounds.y
            && vertical_pos < bounds.y + bounds.height)
        {
            return false;
        }
        match Crossings::find_crossings(
            &self.curves,
            horizontal_pos,
            vertical_pos,
            horizontal_pos + weight_val,
            vertical_pos + height,
        ) {
            Some(gamma) => gamma.is_empty(),
            None => true,
        }
    }
}
