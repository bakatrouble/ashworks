// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Crossings`
//! (Java abstract class + `EvenOdd`/`NonZero`
//! subclasses as one struct with a kind tag;
//! `print()` debug output dropped).

#![expect(
    clippy::float_cmp,
    reason = "crossing collection tests copied segment coordinates for exact identity at shared scanline bounds"
)]

use std::rc::Rc;

use super::curve::Curve;
use crate::flash::math::point2d::Point2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

pub(super) fn set_at(v: &mut Vec<f64>, i: usize, x: f64) {
    if i == v.len() {
        v.push(x);
    } else {
        v[i] = x;
    }
}

pub(super) fn set_at_i32(v: &mut Vec<i32>, i: usize, x: i32) {
    if i == v.len() {
        v.push(x);
    } else {
        v[i] = x;
    }
}

/// Crossing accumulator (Java `Crossings`).
#[derive(Debug, Clone)]
pub struct Crossings {
    /// True for NonZero, false for EvenOdd.
    pub nonzero: bool,
    pub(super) yranges: Vec<f64>,
    pub(super) crosscounts: Vec<i32>,
    xlo: f64,
    ylo: f64,
    xhi: f64,
    yhi: f64,
}

impl Crossings {
    /// New even-odd accumulator (Java
    /// `new EvenOdd(...)`).
    #[must_use]
    pub fn even_odd(xlo: f64, ylo: f64, xhi: f64, yhi: f64) -> Self {
        Self {
            nonzero: false,
            yranges: Vec::new(),
            crosscounts: Vec::new(),
            xlo,
            ylo,
            xhi,
            yhi,
        }
    }

    /// New non-zero accumulator (Java
    /// `new NonZero(...)`).
    #[must_use]
    pub fn non_zero(xlo: f64, ylo: f64, xhi: f64, yhi: f64) -> Self {
        Self {
            nonzero: true,
            yranges: Vec::new(),
            crosscounts: Vec::new(),
            xlo,
            ylo,
            xhi,
            yhi,
        }
    }

    /// Left bound (Java `getXLo`).
    #[must_use]
    pub const fn get_x_lo(&self) -> f64 {
        self.xlo
    }

    /// Top bound (Java `getYLo`).
    #[must_use]
    pub const fn get_y_lo(&self) -> f64 {
        self.ylo
    }

    /// Right bound (Java `getXHi`).
    #[must_use]
    pub const fn get_x_hi(&self) -> f64 {
        self.xhi
    }

    /// Bottom bound (Java `getYHi`).
    #[must_use]
    pub const fn get_y_hi(&self) -> f64 {
        self.yhi
    }

    /// Recorded range count is zero (Java
    /// `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.yranges.is_empty()
    }

    /// Y ranges (Java `yranges[0..limit]`).
    #[must_use]
    pub fn yranges(&self) -> &[f64] {
        &self.yranges
    }

    /// Whether ranges cover `[ystart, yend]`
    /// (Java `covers`).
    #[must_use]
    pub fn covers(&self, ystart_in: f64, yend: f64) -> bool {
        if !self.nonzero {
            return self.yranges.len() == 2
                && self.yranges[0] <= ystart_in
                && self.yranges[1] >= yend;
        }
        let mut ystart = ystart_in;
        let mut i = 0_usize;
        while i < self.yranges.len() {
            let ylo = self.yranges[i];
            let yhi = self.yranges[i + 1];
            i += 2;
            if ystart >= yhi {
                continue;
            }
            if ystart < ylo {
                return false;
            }
            if yend <= yhi {
                return true;
            }
            ystart = yhi;
        }
        ystart >= yend
    }

    /// Records a crossing range (Java `record`
    /// dispatch).
    pub fn record(&mut self, ystart: f64, yend: f64, direction: i32) {
        if self.nonzero {
            self.record_nonzero(ystart, yend, direction);
        } else {
            self.record_even_odd(ystart, yend);
        }
    }

    /// Line accumulation (Java `accumulateLine`
    /// both overloads).
    pub fn accumulate_line(&mut self, from: Point2d, to: Point2d) -> bool {
        if from.y <= to.y {
            self.accumulate_line_dir(from, to, 1)
        } else {
            self.accumulate_line_dir(to, from, -1)
        }
    }

    fn accumulate_line_dir(&mut self, from: Point2d, to: Point2d, direction: i32) -> bool {
        if self.yhi <= from.y || self.ylo >= to.y {
            return false;
        }
        if from.x >= self.xhi && to.x >= self.xhi {
            return false;
        }
        if from.y == to.y {
            return from.x >= self.xlo || to.x >= self.xlo;
        }
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        let (xstart, ystart) = if from.y < self.ylo {
            (from.x + (self.ylo - from.y) * dx / dy, self.ylo)
        } else {
            (from.x, from.y)
        };
        let (xend, yend) = if self.yhi < to.y {
            (from.x + (self.yhi - from.y) * dx / dy, self.yhi)
        } else {
            (to.x, to.y)
        };
        if xstart >= self.xhi && xend >= self.xhi {
            return false;
        }
        if xstart > self.xlo || xend > self.xlo {
            return true;
        }
        self.record(ystart, yend, direction);
        false
    }

    /// Quad accumulation (Java `accumulateQuad`).
    pub fn accumulate_quad(&mut self, start: Point2d, coords: &[f64]) -> bool {
        if start.y < self.ylo && coords[1] < self.ylo && coords[3] < self.ylo {
            return false;
        }
        if start.y > self.yhi && coords[1] > self.yhi && coords[3] > self.yhi {
            return false;
        }
        if start.x > self.xhi && coords[0] > self.xhi && coords[2] > self.xhi {
            return false;
        }
        if start.x < self.xlo && coords[0] < self.xlo && coords[2] < self.xlo {
            if start.y < coords[3] {
                self.record(start.y.max(self.ylo), coords[3].min(self.yhi), 1);
            } else if start.y > coords[3] {
                self.record(coords[3].max(self.ylo), start.y.min(self.yhi), -1);
            }
            return false;
        }
        let mut tmp: Vec<Rc<Curve>> = Vec::new();
        Curve::insert_quad(&mut tmp, start, coords);
        for c in &tmp {
            if c.accumulate_crossings(self) {
                return true;
            }
        }
        false
    }

    /// Cubic accumulation (Java `accumulateCubic`).
    pub fn accumulate_cubic(&mut self, start: Point2d, coords: &[f64]) -> bool {
        if start.y < self.ylo
            && coords[1] < self.ylo
            && coords[3] < self.ylo
            && coords[5] < self.ylo
        {
            return false;
        }
        if start.y > self.yhi
            && coords[1] > self.yhi
            && coords[3] > self.yhi
            && coords[5] > self.yhi
        {
            return false;
        }
        if start.x > self.xhi
            && coords[0] > self.xhi
            && coords[2] > self.xhi
            && coords[4] > self.xhi
        {
            return false;
        }
        if start.x < self.xlo
            && coords[0] < self.xlo
            && coords[2] < self.xlo
            && coords[4] < self.xlo
        {
            if start.y <= coords[5] {
                self.record(start.y.max(self.ylo), coords[5].min(self.yhi), 1);
            } else {
                self.record(coords[5].max(self.ylo), start.y.min(self.yhi), -1);
            }
            return false;
        }
        let mut tmp: Vec<Rc<Curve>> = Vec::new();
        Curve::insert_cubic(&mut tmp, start, coords);
        for c in &tmp {
            if c.accumulate_crossings(self) {
                return true;
            }
        }
        false
    }

    /// Crossings over a curve list (Java static
    /// `findCrossings(Vector)`); `None` on a hit.
    #[must_use]
    pub fn find_crossings(
        curves: &[Rc<Curve>],
        xlo: f64,
        ylo: f64,
        xhi: f64,
        yhi: f64,
    ) -> Option<Self> {
        let mut cross = Self::even_odd(xlo, ylo, xhi, yhi);
        for c in curves {
            if c.accumulate_crossings(&mut cross) {
                return None;
            }
        }
        Some(cross)
    }

    /// Crossings over path segments (Java static
    /// `findCrossings(PathIterator, ...)`).
    #[must_use]
    pub fn find_crossings_path(
        segments: &[PathSegment],
        winding_nonzero: bool,
        xlo: f64,
        ylo: f64,
        xhi: f64,
        yhi: f64,
    ) -> Option<Self> {
        Self::find_crossings_path_inner(segments, winding_nonzero, xlo, ylo, xhi, yhi)
    }

    fn find_crossings_path_inner(
        segments: &[PathSegment],
        nonzero: bool,
        xlo: f64,
        ylo: f64,
        xhi: f64,
        yhi: f64,
    ) -> Option<Self> {
        let mut cross = if nonzero {
            Self::non_zero(xlo, ylo, xhi, yhi)
        } else {
            Self::even_odd(xlo, ylo, xhi, yhi)
        };
        let mut move_to = Point2d::new(0.0, 0.0);
        let mut current = Point2d::new(0.0, 0.0);
        for seg in segments {
            match *seg {
                PathSegment::MoveTo(pt) => {
                    if move_to.y != current.y && cross.accumulate_line(current, move_to) {
                        return None;
                    }
                    move_to = pt;
                    current = pt;
                }
                PathSegment::LineTo(pt) => {
                    if cross.accumulate_line(current, pt) {
                        return None;
                    }
                    current = pt;
                }
                PathSegment::QuadTo(ctrl, end) => {
                    let coords = [ctrl.x, ctrl.y, end.x, end.y];
                    if cross.accumulate_quad(current, &coords) {
                        return None;
                    }
                    current = end;
                }
                PathSegment::CubicTo(c1, c2, end) => {
                    let coords = [c1.x, c1.y, c2.x, c2.y, end.x, end.y];
                    if cross.accumulate_cubic(current, &coords) {
                        return None;
                    }
                    current = end;
                }
                PathSegment::Close => {
                    if move_to.y != current.y && cross.accumulate_line(current, move_to) {
                        return None;
                    }
                    current = move_to;
                }
            }
        }
        if move_to.y != current.y && cross.accumulate_line(current, move_to) {
            return None;
        }
        Some(cross)
    }
}
