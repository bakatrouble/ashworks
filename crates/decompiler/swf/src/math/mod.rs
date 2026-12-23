// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.math`
//! (Bezier geometry helpers used by the shape
//! fixers; Java `Point2D`/`Rectangle2D` port as
//! `Point2d`/`Rect2d`).

pub mod area;
pub mod bezier_edge;
pub mod bezier_edge_eval;
pub mod bezier_edge_intersect;
pub mod bezier_utils;
pub mod distances;
pub mod export_rectangle;
pub mod intersections;
pub mod intersections_bezier;
pub mod matrix;
pub mod matrix_parse;
/// Path segments + orientation area helpers (defined here in
/// the math leaf; `xfl::shapefixer` re-exports this module).
pub mod path_area;
/// 2D point (Java commonshape `Point`); the exporter-side
/// geometry leaf shared with the scaling-grid tag.
pub mod point;
pub mod point2d;
pub mod polynomial;
pub mod polynomial_quartic;

pub use area::BezierArea;
pub use bezier_edge::BezierEdge;
pub use bezier_utils::BezierUtils;
pub use distances::Distances;
pub use intersections::Intersections;
pub use point2d::{Point2d, Rect2d};
pub use polynomial::Polynomial;
