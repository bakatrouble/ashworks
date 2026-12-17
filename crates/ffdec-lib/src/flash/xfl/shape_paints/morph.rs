// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `ShapePaints`: the morph
//! overloads (Java `hasOverlappingFills(
//! MorphShapeTag)`, ShapePaints.java:100-112).

use crate::flash::math::area::WindingRule;
use crate::flash::types::shape_with_style::ShapeWithStyle;

use super::ShapePaints;

impl ShapePaints {
    /// Precomputed morph-ratio shapes probe
    /// (callers pass the ratio shapes; see
    /// `has_overlapping_fills_morph` for the
    /// Java overload that interpolates itself).
    #[must_use]
    pub fn has_overlapping_fills_at_ratios(
        shape_num: i32,
        shapes_at_ratios: &[ShapeWithStyle],
    ) -> bool {
        shapes_at_ratios
            .iter()
            .any(|shape| Self::has_overlapping_fills(shape_num, shape, WindingRule::EvenOdd))
    }

    /// Morph overlap probe (Java
    /// `hasOverlappingFills(MorphShapeTag)`,
    /// ShapePaints.java:100-112): fewer than two
    /// morph fills never overlap; otherwise the
    /// shapeNum maps 1->3 / 2->4 and ratios
    /// 0/32768/65535 are probed via
    /// `getShapeAtRatio` (supplied as a closure:
    /// `|ratio| tag.get_shape_at_ratio(ratio)`).
    #[must_use]
    pub fn has_overlapping_fills_morph<F>(
        morph_shape_num: i32,
        morph_fill_count: usize,
        shape_at_ratio: F,
    ) -> bool
    where
        F: Fn(i32) -> ShapeWithStyle,
    {
        if morph_fill_count < 2 {
            return false;
        }
        let shape_num = if morph_shape_num == 1 { 3 } else { 4 };
        [0, 32768, 65535].iter().any(|&ratio| {
            Self::has_overlapping_fills(shape_num, &shape_at_ratio(ratio), WindingRule::EvenOdd)
        })
    }
}
