// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.math.area`
//! (the `BezierArea` CAG package adapted for
//! FFDec on 2026-11-17 from the JDK `AreaOp`
//! machinery; see `NOTICE.txt` in the Java
//! package). Java `Vector<Curve>` ports as
//! `Vec<Rc<Curve>>` so Java reference identity
//! (used by `CurveLink.absorb`) is preserved.

pub mod area_op;
pub mod area_op_prune;
pub mod bezier_area;
pub mod bezier_area_ops;
pub mod bezier_area_path;
pub mod bezier_area_query;
pub mod chain_end;
pub mod crossings;
pub mod crossings_evenodd;
pub mod crossings_nonzero;
pub mod cubic_curve;
pub mod cubic_insert;
pub mod cubic_roots;
pub mod curve;
pub mod curve_accumulate;
pub mod curve_compare;
pub mod curve_crossings_path;
pub mod curve_find_intersect;
pub mod curve_find_intersect_parts;
pub mod curve_insert;
pub mod curve_link;
pub mod curve_rect_crossings;
pub mod curve_rect_crossings_cubic;
pub mod curve_segment;
pub mod edge;
pub mod line_curve;
pub mod point_curve;
pub mod quadratic_curve;
pub mod quadratic_equation;

pub use bezier_area::{AffineTransform, BezierArea};
pub use crossings::Crossings;
pub use curve::Curve;

/// Fill rule (Java `PathIterator` winding rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindingRule {
    /// Even-odd fill (Java `WIND_EVEN_ODD`).
    EvenOdd,
    /// Non-zero winding fill (Java
    /// `WIND_NON_ZERO`).
    NonZero,
}
