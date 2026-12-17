// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.shaperecords.SHAPERECORD`
//! (Java abstract class → enum; geometry/rendering
//! helpers deferred, per-record point movement
//! ported).

use super::curved_edge_record::CurvedEdgeRecord;
use super::end_shape_record::EndShapeRecord;
use super::straight_edge_record::StraightEdgeRecord;
use super::style_change_record::StyleChangeRecord;

/// Shape record (Java abstract `SHAPERECORD`).
#[derive(Debug, Clone)]
pub enum ShapeRecord {
    /// Style change (Java `StyleChangeRecord`).
    StyleChange(StyleChangeRecord),
    /// Straight edge (Java `StraightEdgeRecord`).
    Straight(StraightEdgeRecord),
    /// Curved edge (Java `CurvedEdgeRecord`).
    Curved(CurvedEdgeRecord),
    /// End marker (Java `EndShapeRecord`).
    End(EndShapeRecord),
}

impl ShapeRecord {
    /// End-of-shape marker (Java
    /// `instanceof EndShapeRecord`).
    #[must_use]
    pub const fn is_end(&self) -> bool {
        matches!(self, Self::End(_))
    }

    /// Whether the record is a move (Java
    /// `isMove`; style changes are not moves,
    /// edges are, end is not).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        match self {
            Self::StyleChange(_) => false,
            Self::Straight(r) => r.is_move(),
            Self::Curved(r) => r.is_move(),
            Self::End(r) => r.is_move(),
        }
    }

    /// X after this record (Java `changeX`).
    #[must_use]
    pub fn change_x(&self, x: i32) -> i32 {
        match self {
            Self::StyleChange(r) => r.change_x(x),
            Self::Straight(r) => r.change_x(x),
            Self::Curved(r) => r.change_x(x),
            Self::End(r) => r.change_x(x),
        }
    }

    /// Y after this record (Java `changeY`).
    #[must_use]
    pub fn change_y(&self, y: i32) -> i32 {
        match self {
            Self::StyleChange(r) => r.change_y(y),
            Self::Straight(r) => r.change_y(y),
            Self::Curved(r) => r.change_y(y),
            Self::End(r) => r.change_y(y),
        }
    }
}
