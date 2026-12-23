// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.CurvedEdgeRecordAdvanced`.

use crate::flash::math::point2d::java_round;
use crate::flash::math::point2d::java_round_i32;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::numconv::count_f64_i32;

/// Advanced curved edge (Java
/// `CurvedEdgeRecordAdvanced`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CurvedEdgeRecordAdvanced {
    /// Control delta X (Java `controlDeltaX`).
    pub control_delta_x: f64,
    /// Control delta Y (Java `controlDeltaY`).
    pub control_delta_y: f64,
    /// Anchor delta X (Java `anchorDeltaX`).
    pub anchor_delta_x: f64,
    /// Anchor delta Y (Java `anchorDeltaY`).
    pub anchor_delta_y: f64,
}

impl CurvedEdgeRecordAdvanced {
    /// New curved edge (Java
    /// `(int,int,int,int)` constructor).
    #[must_use]
    pub const fn new(
        control_delta_x: i32,
        control_delta_y: i32,
        anchor_delta_x: i32,
        anchor_delta_y: i32,
    ) -> Self {
        Self {
            control_delta_x: count_f64_i32(control_delta_x),
            control_delta_y: count_f64_i32(control_delta_y),
            anchor_delta_x: count_f64_i32(anchor_delta_x),
            anchor_delta_y: count_f64_i32(anchor_delta_y),
        }
    }

    /// From a basic record (Java
    /// `(CurvedEdgeRecord)` constructor).
    #[must_use]
    pub fn from_basic(cer: &CurvedEdgeRecord) -> Self {
        Self {
            control_delta_x: f64::from(cer.control_delta_x),
            control_delta_y: f64::from(cer.control_delta_y),
            anchor_delta_x: f64::from(cer.anchor_delta_x),
            anchor_delta_y: f64::from(cer.anchor_delta_y),
        }
    }

    /// X after the edge (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: f64) -> f64 {
        x + self.control_delta_x + self.anchor_delta_x
    }

    /// Y after the edge (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: f64) -> f64 {
        y + self.control_delta_y + self.anchor_delta_y
    }

    /// Basic-precision record (Java
    /// `toBasicRecord`).
    #[must_use]
    pub fn to_basic_record(&self) -> CurvedEdgeRecord {
        let mut ret = CurvedEdgeRecord {
            control_delta_x: java_round_i32(self.control_delta_x),
            control_delta_y: java_round_i32(self.control_delta_y),
            anchor_delta_x: java_round_i32(self.anchor_delta_x),
            anchor_delta_y: java_round_i32(self.anchor_delta_y),
            ..CurvedEdgeRecord::default()
        };
        ret.calculate_bits();
        ret
    }

    /// Rounds deltas in place (Java `round`).
    pub fn round(&mut self) {
        self.control_delta_x = java_round(self.control_delta_x);
        self.control_delta_y = java_round(self.control_delta_y);
        self.anchor_delta_x = java_round(self.anchor_delta_x);
        self.anchor_delta_y = java_round(self.anchor_delta_y);
    }
}
