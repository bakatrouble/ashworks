// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.xfl.shapefixer`
//! (shape fixing for FLA/XFL export; see
//!  census).
//! `package-info.java` is a Java package doc
//! (N/A).

pub mod curved_edge_record_advanced;
pub mod morph_shape_fixer;
pub mod morph_shape_fixer_holes;
pub mod morph_shape_fixer_merge;
/// Path-area helpers (defined in `flash::math::path_area`, the
/// math leaf below the shape fixers); re-exported here for the
/// existing `shapefixer::path_area` path.
pub use crate::flash::math::path_area;
pub mod path_converter_app;
pub mod shape_fixer;
pub mod shape_fixer_legacy;
pub mod shape_fixer_sweep;
pub mod shape_fixer_tiny;
pub mod shape_record_advanced;
pub mod straight_edge_record_advanced;
pub mod style_change_record_advanced;
pub mod switched_fill_sides_fixer;
pub mod switched_fill_sides_fixer_fix;
pub mod switched_fill_sides_fixer_float;
pub mod switched_fill_sides_fixer_float_clean;
pub mod switched_fill_sides_fixer_float_fix;

pub use curved_edge_record_advanced::CurvedEdgeRecordAdvanced;
pub use morph_shape_fixer::MorphShapeFixer;
pub use path_area::{Orientation, PathSegment};
pub use shape_fixer::{NoHook, ShapeFixer, ShapeFixerHook};
pub use shape_record_advanced::ShapeRecordAdvanced;
pub use straight_edge_record_advanced::StraightEdgeRecordAdvanced;
pub use style_change_record_advanced::StyleChangeRecordAdvanced;
