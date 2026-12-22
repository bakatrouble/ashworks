// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.xfl.shapefixer.StyleChangeRecordAdvanced`.

use crate::flash::math::point2d::{java_round, java_round_i32};
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

/// Advanced style change (Java
/// `StyleChangeRecordAdvanced`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "StyleChangeRecordAdvanced mirrors the StyleChangeRecord state bits plus resolved styles; each state bit is consulted independently during shape fixing"
)]
#[derive(Debug, Clone, Default)]
pub struct StyleChangeRecordAdvanced {
    /// New styles state (Java `stateNewStyles`).
    pub state_new_styles: bool,
    /// Line style state (Java `stateLineStyle`).
    pub state_line_style: bool,
    /// Fill style 1 state (Java `stateFillStyle1`).
    pub state_fill_style1: bool,
    /// Fill style 0 state (Java `stateFillStyle0`).
    pub state_fill_style0: bool,
    /// Move-to state (Java `stateMoveTo`).
    pub state_move_to: bool,
    /// Move delta X (Java `moveDeltaX`).
    pub move_delta_x: f64,
    /// Move delta Y (Java `moveDeltaY`).
    pub move_delta_y: f64,
    /// Fill style 0 index (Java `fillStyle0`).
    pub fill_style0: i32,
    /// Fill style 1 index (Java `fillStyle1`).
    pub fill_style1: i32,
    /// Line style index (Java `lineStyle`).
    pub line_style: i32,
    /// New fill styles (Java `fillStyles`).
    pub fill_styles: Option<FillStyleArray>,
    /// New line styles (Java `lineStyles`).
    pub line_styles: Option<LineStyleArray>,
}

impl StyleChangeRecordAdvanced {
    /// From a basic record (Java
    /// `(StyleChangeRecord)` constructor).
    #[must_use]
    pub fn from_basic(scr: &StyleChangeRecord) -> Self {
        Self {
            state_new_styles: scr.state_new_styles,
            state_line_style: scr.state_line_style,
            state_fill_style0: scr.state_fill_style0,
            state_fill_style1: scr.state_fill_style1,
            state_move_to: scr.state_move_to,
            move_delta_x: f64::from(scr.move_delta_x),
            move_delta_y: f64::from(scr.move_delta_y),
            fill_style0: scr.fill_style0,
            fill_style1: scr.fill_style1,
            line_style: scr.line_style,
            fill_styles: scr.fill_styles.clone(),
            line_styles: scr.line_styles.clone(),
        }
    }

    /// Basic-precision record (Java
    /// `toBasicRecord`; `moveBits` and the new
    /// style bit counts stay zero upstream).
    #[must_use]
    pub fn to_basic_record(&self) -> StyleChangeRecord {
        StyleChangeRecord {
            state_new_styles: self.state_new_styles,
            state_line_style: self.state_line_style,
            state_fill_style0: self.state_fill_style0,
            state_fill_style1: self.state_fill_style1,
            state_move_to: self.state_move_to,
            move_delta_x: java_round_i32(self.move_delta_x),
            move_delta_y: java_round_i32(self.move_delta_y),
            fill_style0: self.fill_style0,
            fill_style1: self.fill_style1,
            line_style: self.line_style,
            fill_styles: self.fill_styles.clone(),
            line_styles: self.line_styles.clone(),
            ..StyleChangeRecord::default()
        }
    }

    /// X after the record (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: f64) -> f64 {
        if self.state_move_to {
            self.move_delta_x
        } else {
            x
        }
    }

    /// Y after the record (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: f64) -> f64 {
        if self.state_move_to {
            self.move_delta_y
        } else {
            y
        }
    }

    /// Rounds the move target in place when
    /// moving (Java `round`).
    pub fn round(&mut self) {
        if self.state_move_to {
            self.move_delta_x = java_round(self.move_delta_x);
            self.move_delta_y = java_round(self.move_delta_y);
        }
    }
}
