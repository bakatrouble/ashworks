// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.StraightEdgeRecordAdvanced`.

use crate::flash::math::point2d::{java_round, java_round_i32};
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;

/// Advanced straight edge (Java
/// `StraightEdgeRecordAdvanced`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StraightEdgeRecordAdvanced {
    /// Delta X (Java `deltaX`).
    pub delta_x: f64,
    /// Delta Y (Java `deltaY`).
    pub delta_y: f64,
}

impl StraightEdgeRecordAdvanced {
    /// New straight edge (Java
    /// `(double,double)` constructor).
    #[must_use]
    pub const fn new(delta_x: f64, delta_y: f64) -> Self {
        Self { delta_x, delta_y }
    }

    /// From a basic record (Java
    /// `(StraightEdgeRecord)` constructor).
    #[must_use]
    pub fn from_basic(ser: &StraightEdgeRecord) -> Self {
        Self {
            delta_x: f64::from(ser.delta_x),
            delta_y: f64::from(ser.delta_y),
        }
    }

    /// X after the edge (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: f64) -> f64 {
        x + self.delta_x
    }

    /// Y after the edge (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: f64) -> f64 {
        y + self.delta_y
    }

    /// Basic-precision record (Java
    /// `toBasicRecord`: general line, rounded,
    /// simplified).
    #[must_use]
    pub fn to_basic_record(&self) -> StraightEdgeRecord {
        let mut ret = StraightEdgeRecord {
            general_line_flag: true,
            delta_x: java_round_i32(self.delta_x),
            delta_y: java_round_i32(self.delta_y),
            ..StraightEdgeRecord::default()
        };
        ret.simplify();
        ret
    }

    /// Rounds deltas in place (Java `round`).
    pub fn round(&mut self) {
        self.delta_x = java_round(self.delta_x);
        self.delta_y = java_round(self.delta_y);
    }
}
