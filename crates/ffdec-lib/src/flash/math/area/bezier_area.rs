// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.BezierArea`
//! (Java `Shape` input ports as `PathSegment`
//! lists; `AffineTransform` is a minimal
//! 2x3 adapter; flattened iteration approximates
//! AWT `FlatteningPathIterator` by midpoint
//! subdivision to the requested flatness).

#![expect(
    clippy::float_cmp,
    reason = "Java source compares doubles exactly (==/!=) at these sites"
)]

use std::cell::RefCell;
use std::rc::Rc;

use super::WindingRule;
use super::area_op::{AreaOp, AreaOpKind};
use super::bezier_area_path::{flatten_segments, path_to_curves};
use super::curve::Curve;
use crate::flash::math::point2d::Rect2d;
use crate::flash::xfl::shapefixer::path_area::PathSegment;

/// 2x3 affine transform (Java
/// `AffineTransform` adapter: `x' = m00*x +
/// m01*y + m02`, `y' = m10*x + m11*y + m12`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AffineTransform {
    /// m00.
    pub m00: f64,
    /// m10.
    pub m10: f64,
    /// m01.
    pub m01: f64,
    /// m11.
    pub m11: f64,
    /// m02 (X translation).
    pub m02: f64,
    /// m12 (Y translation).
    pub m12: f64,
}

impl AffineTransform {
    /// Identity transform.
    #[must_use]
    pub fn identity() -> Self {
        Self {
            m00: 1.0,
            m10: 0.0,
            m01: 0.0,
            m11: 1.0,
            m02: 0.0,
            m12: 0.0,
        }
    }

    /// Translation transform.
    #[must_use]
    pub const fn translate(tx: f64, ty: f64) -> Self {
        Self {
            m00: 1.0,
            m10: 0.0,
            m01: 0.0,
            m11: 1.0,
            m02: tx,
            m12: ty,
        }
    }

    /// Scale transform.
    #[must_use]
    pub const fn scale(sx: f64, sy: f64) -> Self {
        Self {
            m00: sx,
            m10: 0.0,
            m01: 0.0,
            m11: sy,
            m02: 0.0,
            m12: 0.0,
        }
    }

    /// Applies to a point.
    #[must_use]
    pub fn transform_point(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.m00 * x + self.m01 * y + self.m02,
            self.m10 * x + self.m11 * y + self.m12,
        )
    }

    fn transform_segment(&self, seg: &PathSegment) -> PathSegment {
        let tp = |pt: crate::flash::math::point2d::Point2d| {
            let (x, y) = self.transform_point(pt.x, pt.y);
            crate::flash::math::point2d::Point2d::new(x, y)
        };
        match *seg {
            PathSegment::MoveTo(pt) => PathSegment::MoveTo(tp(pt)),
            PathSegment::LineTo(pt) => PathSegment::LineTo(tp(pt)),
            PathSegment::QuadTo(a, b) => PathSegment::QuadTo(tp(a), tp(b)),
            PathSegment::CubicTo(a, b, c) => PathSegment::CubicTo(tp(a), tp(b), tp(c)),
            PathSegment::Close => PathSegment::Close,
        }
    }
}

/// Integer bounds (Java `Rectangle` from
/// `getBounds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRect {
    /// X (Java `x`).
    pub x: i32,
    /// Y (Java `y`).
    pub y: i32,
    /// Width (Java `width`).
    pub width: i32,
    /// Height (Java `height`).
    pub height: i32,
}

/// Bezier area (Java `BezierArea`).
#[derive(Debug)]
pub struct BezierArea {
    pub(super) curves: Vec<Rc<Curve>>,
    cached_bounds: RefCell<Option<Rect2d>>,
}

impl Clone for BezierArea {
    fn clone(&self) -> Self {
        Self::from_area(self)
    }
}

pub(super) fn op_calculate(
    kind: AreaOpKind,
    left: &[Rc<Curve>],
    right: &[Rc<Curve>],
) -> Vec<Rc<Curve>> {
    AreaOp::new(kind).calculate(left, right)
}

impl BezierArea {
    /// Empty area (Java default constructor).
    #[must_use]
    pub fn new_empty() -> Self {
        Self {
            curves: Vec::new(),
            cached_bounds: RefCell::new(None),
        }
    }

    /// Area from path segments (Java
    /// `BezierArea(Shape)`).
    #[must_use]
    pub fn from_path(segments: &[PathSegment], winding: WindingRule) -> Self {
        Self {
            curves: path_to_curves(segments, winding),
            cached_bounds: RefCell::new(None),
        }
    }

    /// Copy of another area sharing curves
    /// (Java `BezierArea(BezierArea)`).
    #[must_use]
    pub fn from_area(other: &Self) -> Self {
        Self {
            curves: other.curves.clone(),
            cached_bounds: RefCell::new(None),
        }
    }

    /// Stored curves (Java `curves` field;
    /// exposed for the fixer ports).
    #[must_use]
    pub fn curves(&self) -> &[Rc<Curve>] {
        &self.curves
    }

    pub(super) fn invalidate_bounds(&self) {
        *self.cached_bounds.borrow_mut() = None;
    }

    /// Clears the area (Java `reset`).
    pub fn reset(&mut self) {
        self.curves = Vec::new();
        self.invalidate_bounds();
    }

    /// Encloses no area (Java `isEmpty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }

    pub(super) fn get_cached_bounds(&self) -> Rect2d {
        if let Some(bounds) = *self.cached_bounds.borrow() {
            return bounds;
        }
        let mut r = Rect2d::new(0.0, 0.0, 0.0, 0.0);
        if !self.curves.is_empty() {
            let first = &self.curves[0];
            r = Rect2d::new(first.get_x0(), first.get_y0(), 0.0, 0.0);
            for curve in self.curves.iter().skip(1) {
                curve.enlarge(&mut r);
            }
        }
        *self.cached_bounds.borrow_mut() = Some(r);
        r
    }

    /// Precise bounds (Java `getBounds2D`).
    #[must_use]
    pub fn get_bounds2d(&self) -> Rect2d {
        self.get_cached_bounds()
    }

    /// Integer bounds (Java `getBounds`).
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java getBounds narrows double bounds to ints"
    )]
    pub fn get_bounds(&self) -> IntRect {
        let r = self.get_cached_bounds();
        let x = r.x.floor();
        let y = r.y.floor();
        let x2 = (r.x + r.width).ceil();
        let y2 = (r.y + r.height).ceil();
        IntRect {
            x: x as i32,
            y: y as i32,
            width: (x2 - x) as i32,
            height: (y2 - y) as i32,
        }
    }

    /// Outline segments (Java
    /// `BezierAreaIterator` state machine).
    #[must_use]
    pub fn path_segments(&self) -> Vec<PathSegment> {
        self.path_segments_transformed(None)
    }

    pub(super) fn path_segments_transformed(
        &self,
        at: Option<&AffineTransform>,
    ) -> Vec<PathSegment> {
        let mut out: Vec<PathSegment> = Vec::new();
        let mut index: usize = 0;
        let mut prevcurve: Option<Rc<Curve>> = None;
        let mut thiscurve: Option<Rc<Curve>> = if self.curves.is_empty() {
            None
        } else {
            Some(Rc::clone(&self.curves[0]))
        };
        while prevcurve.is_some() || thiscurve.is_some() {
            // currentSegment
            let seg = if let Some(prev) = &prevcurve {
                let _ = prev;
                match &thiscurve {
                    None => PathSegment::Close,
                    Some(curve) if curve.get_order() == 0 => PathSegment::Close,
                    Some(curve) => PathSegment::LineTo(crate::flash::math::point2d::Point2d::new(
                        curve.get_x0(),
                        curve.get_y0(),
                    )),
                }
            } else if let Some(curve) = &thiscurve {
                curve.get_segment()
            } else {
                break;
            };
            out.push(match at {
                Some(t) => t.transform_segment(&seg),
                None => seg,
            });
            // next()
            if prevcurve.is_some() {
                prevcurve = None;
            } else {
                prevcurve = thiscurve.take();
                index += 1;
                if index < self.curves.len() {
                    let next_curve = Rc::clone(&self.curves[index]);
                    let join = prevcurve.as_ref().is_some_and(|prev| {
                        next_curve.get_order() != 0
                            && prev.get_x1() == next_curve.get_x0()
                            && prev.get_y1() == next_curve.get_y0()
                    });
                    thiscurve = Some(next_curve);
                    if join {
                        prevcurve = None;
                    }
                } else {
                    thiscurve = None;
                }
            }
        }
        out
    }

    /// Flattened outline segments (Java
    /// `getPathIterator(at, flatness)`; curves
    /// subdivided at flatness by midpoint
    /// halving, deviation documented at module
    /// level).
    #[must_use]
    pub fn path_segments_flat(&self, flatness: f64) -> Vec<PathSegment> {
        let segments = self.path_segments();
        flatten_segments(&segments, flatness)
    }
}
