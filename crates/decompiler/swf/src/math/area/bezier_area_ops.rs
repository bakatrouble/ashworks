// SPDX-License-Identifier: LGPL-3.0-or-later
//! CAG operations split from `bezier_area.rs`
//! (Java `BezierArea` add/subtract/intersect/
//! exclusiveOr/equals/transform).

use super::WindingRule;
use super::area_op::AreaOpKind;
use super::bezier_area::{AffineTransform, BezierArea, op_calculate};
use super::bezier_area_path::path_to_curves;

impl BezierArea {
    /// Union (Java `add`).
    pub fn add(&mut self, rhs: &Self) {
        self.curves = op_calculate(AreaOpKind::Add, &self.curves, &rhs.curves);
        self.invalidate_bounds();
    }

    /// Difference (Java `subtract`).
    pub fn subtract(&mut self, rhs: &Self) {
        self.curves = op_calculate(AreaOpKind::Sub, &self.curves, &rhs.curves);
        self.invalidate_bounds();
    }

    /// Intersection in place (Java `intersect`).
    pub fn intersect(&mut self, rhs: &Self) {
        self.curves = op_calculate(AreaOpKind::Int, &self.curves, &rhs.curves);
        self.invalidate_bounds();
    }

    /// Symmetric difference (Java
    /// `exclusiveOr`).
    pub fn exclusive_or(&mut self, rhs: &Self) {
        self.curves = op_calculate(AreaOpKind::Xor, &self.curves, &rhs.curves);
        self.invalidate_bounds();
    }

    /// Geometric equality via XOR emptiness
    /// (Java `equals`).
    #[must_use]
    pub fn equals_area(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        op_calculate(AreaOpKind::Xor, &self.curves, &other.curves).is_empty()
    }

    /// Transforms in place (Java `transform`;
    /// rebuilt through the non-zero iterator).
    pub fn transform(&mut self, t: &AffineTransform) {
        let segments = self.path_segments_transformed(Some(t));
        self.curves = path_to_curves(&segments, WindingRule::NonZero);
        self.invalidate_bounds();
    }

    /// Transformed copy (Java
    /// `createTransformedArea`).
    #[must_use]
    pub fn create_transformed_area(&self, t: &AffineTransform) -> Self {
        let mut copy = Self::from_area(self);
        copy.transform(t);
        copy
    }
}
