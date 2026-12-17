// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.ShapeRecordAdvanced`
//! (Java abstract class → enum; `Serializable`
//! marker dropped).

use crate::flash::types::shaperecords::shape_record::ShapeRecord;

use super::curved_edge_record_advanced::CurvedEdgeRecordAdvanced;
use super::straight_edge_record_advanced::StraightEdgeRecordAdvanced;
use super::style_change_record_advanced::StyleChangeRecordAdvanced;

/// Advanced (double precision) shape record
/// (Java `ShapeRecordAdvanced`).
#[derive(Debug, Clone)]
pub enum ShapeRecordAdvanced {
    /// Style change (Java
    /// `StyleChangeRecordAdvanced`).
    StyleChange(StyleChangeRecordAdvanced),
    /// Curved edge (Java
    /// `CurvedEdgeRecordAdvanced`).
    Curved(CurvedEdgeRecordAdvanced),
    /// Straight edge (Java
    /// `StraightEdgeRecordAdvanced`).
    Straight(StraightEdgeRecordAdvanced),
}

impl ShapeRecordAdvanced {
    /// X after this record (Java `changeX`).
    #[must_use]
    pub fn change_x(&self, x: f64) -> f64 {
        match self {
            Self::StyleChange(r) => r.change_x(x),
            Self::Curved(r) => r.change_x(x),
            Self::Straight(r) => r.change_x(x),
        }
    }

    /// Y after this record (Java `changeY`).
    #[must_use]
    pub fn change_y(&self, y: f64) -> f64 {
        match self {
            Self::StyleChange(r) => r.change_y(y),
            Self::Curved(r) => r.change_y(y),
            Self::Straight(r) => r.change_y(y),
        }
    }

    /// Basic-precision record (Java
    /// `toBasicRecord`).
    #[must_use]
    pub fn to_basic_record(&self) -> ShapeRecord {
        match self {
            Self::StyleChange(r) => ShapeRecord::StyleChange(r.to_basic_record()),
            Self::Curved(r) => ShapeRecord::Curved(r.to_basic_record()),
            Self::Straight(r) => ShapeRecord::Straight(r.to_basic_record()),
        }
    }

    /// Creates an advanced record from a basic
    /// one (Java `createFromSHAPERECORD`; the
    /// `EndShapeRecord` case returns `null`
    /// upstream, here `None`).
    #[must_use]
    pub fn create_from_shape_record(rec: &ShapeRecord) -> Option<Self> {
        match rec {
            ShapeRecord::StyleChange(r) => {
                Some(Self::StyleChange(StyleChangeRecordAdvanced::from_basic(r)))
            }
            ShapeRecord::Curved(r) => Some(Self::Curved(CurvedEdgeRecordAdvanced::from_basic(r))),
            ShapeRecord::Straight(r) => {
                Some(Self::Straight(StraightEdgeRecordAdvanced::from_basic(r)))
            }
            ShapeRecord::End(_) => None,
        }
    }

    /// Rounds coordinates in place (Java
    /// `round`).
    pub fn round(&mut self) {
        match self {
            Self::StyleChange(r) => r.round(),
            Self::Curved(r) => r.round(),
            Self::Straight(r) => r.round(),
        }
    }
}
