// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.types.shaperecords`
//! (record data types; Java rendering/bounds
//! helpers on `SHAPERECORD` deferred).

pub mod curved_edge_record;
pub mod end_shape_record;
pub mod shape_record;
pub mod straight_edge_record;
pub mod style_change_record;

pub use curved_edge_record::CurvedEdgeRecord;
pub use end_shape_record::EndShapeRecord;
pub use shape_record::ShapeRecord;
pub use straight_edge_record::StraightEdgeRecord;
pub use style_change_record::StyleChangeRecord;
