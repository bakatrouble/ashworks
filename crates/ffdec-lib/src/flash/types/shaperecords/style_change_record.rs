// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.shaperecords.StyleChangeRecord`.

use std::fmt;

use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::rect::fits_in_ub;
use crate::flash::types::rect::get_needed_bits_s;

/// Style change record (Java `StyleChangeRecord`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "StyleChangeRecord state bits (newStyles/lineStyle/fillStyle0/fillStyle1/moveTo) are independent spec fields gating the following record data"
)]
#[derive(Debug, Clone, Default)]
pub struct StyleChangeRecord {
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
    /// Move bit count (Java `moveBits`).
    pub move_bits: i32,
    /// Move delta X (Java `moveDeltaX`).
    pub move_delta_x: i32,
    /// Move delta Y (Java `moveDeltaY`).
    pub move_delta_y: i32,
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
    /// New fill bit count (Java `numFillBits`).
    pub num_fill_bits: i32,
    /// New line bit count (Java `numLineBits`).
    pub num_line_bits: i32,
}

impl StyleChangeRecord {
    /// Type flag (Java `typeFlag`).
    pub const TYPE_FLAG: bool = false;

    /// Whether the record moves the pen (Java
    /// `isMove`).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        self.state_move_to
    }

    /// X after the record (Java `changeX`: the
    /// absolute move target when `stateMoveTo`).
    #[must_use]
    pub const fn change_x(&self, x: i32) -> i32 {
        if self.state_move_to {
            self.move_delta_x
        } else {
            x
        }
    }

    /// Y after the record (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: i32) -> i32 {
        if self.state_move_to {
            self.move_delta_y
        } else {
            y
        }
    }

    /// Recomputes `moveBits` (Java
    /// `calculateBits`, StyleChangeRecord.java:146-148:
    /// `getNeededBitsS(moveDeltaX, moveDeltaY)`).
    pub fn calculate_bits(&mut self) {
        self.move_bits = get_needed_bits_s(&[self.move_delta_x, self.move_delta_y]);
    }

    /// Whether the move needs more than UB[5]
    /// bits (Java `isTooLarge`,
    /// StyleChangeRecord.java:151-157).
    pub fn is_too_large(&mut self) -> bool {
        if !self.state_move_to {
            return false;
        }
        self.calculate_bits();
        !fits_in_ub(5, i64::from(self.move_bits))
    }
}

impl fmt::Display for StyleChangeRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[StyleChangeRecord stateNewStyles={}, stateLineStyle={}, stateFillStyle1={}, stateFillStyle0={}, stateMoveTo={}, moveBits={}, moveDeltaX={}, moveDeltaY={}, fillStyle0={}, fillStyle1={}, lineStyle={}]",
            self.state_new_styles,
            self.state_line_style,
            self.state_fill_style1,
            self.state_fill_style0,
            self.state_move_to,
            self.move_bits,
            self.move_delta_x,
            self.move_delta_y,
            self.fill_style0,
            self.fill_style1,
            self.line_style
        )
    }
}
