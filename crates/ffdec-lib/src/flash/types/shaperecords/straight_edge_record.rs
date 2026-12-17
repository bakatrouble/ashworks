// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.shaperecords.StraightEdgeRecord`.

use std::fmt;

use crate::flash::types::rect::{fits_in_ub, get_needed_bits_s};

/// Straight edge record (Java `StraightEdgeRecord`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone, Default)]
pub struct StraightEdgeRecord {
    /// Bit count minus 2 (Java `numBits`).
    pub num_bits: i32,
    /// General line flag (Java `generalLineFlag`).
    pub general_line_flag: bool,
    /// Vertical line flag (Java `vertLineFlag`).
    pub vert_line_flag: bool,
    /// Delta X (Java `deltaX`).
    pub delta_x: i32,
    /// Delta Y (Java `deltaY`).
    pub delta_y: i32,
}

impl StraightEdgeRecord {
    /// Type flag (Java `typeFlag`).
    pub const TYPE_FLAG: bool = true;
    /// Straight flag (Java `straightFlag`).
    pub const STRAIGHT_FLAG: bool = true;
    /// Max num bits (Java `MAX_NUM_BITS`).
    pub const MAX_NUM_BITS: i32 = 15;

    /// X after the edge (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: i32) -> i32 {
        if self.general_line_flag {
            x + self.delta_x
        } else if self.vert_line_flag {
            x
        } else {
            x + self.delta_x
        }
    }

    /// Y after the edge (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: i32) -> i32 {
        if self.general_line_flag || self.vert_line_flag {
            y + self.delta_y
        } else {
            y
        }
    }

    /// Reverses the edge (Java `flip`).
    pub fn flip(&mut self) {
        self.delta_x = -self.delta_x;
        self.delta_y = -self.delta_y;
        self.calculate_bits();
    }

    /// Is a move (Java `isMove`: true).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        true
    }

    /// Recomputes `numBits` (Java `calculateBits`).
    pub fn calculate_bits(&mut self) {
        self.num_bits = get_needed_bits_s(&[self.delta_x, self.delta_y]) - 2;
        if self.num_bits < 0 {
            self.num_bits = 0;
        }
    }

    /// Simplifies flags (Java `simplify`).
    pub fn simplify(&mut self) {
        if self.general_line_flag {
            if self.delta_x == 0 {
                self.general_line_flag = false;
                self.vert_line_flag = true;
            } else if self.delta_y == 0 {
                self.general_line_flag = false;
                self.vert_line_flag = false;
            }
        }
    }

    /// Whether numBits exceeds UB[4] (Java
    /// `isTooLarge`).
    pub fn is_too_large(&mut self) -> bool {
        self.calculate_bits();
        !fits_in_ub(4, i64::from(self.num_bits))
    }

    /// Java `hashCode` chain.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 5;
        hash = 29_i32
            .wrapping_mul(hash)
            .wrapping_add(i32::from(self.general_line_flag));
        hash = 29_i32
            .wrapping_mul(hash)
            .wrapping_add(i32::from(self.vert_line_flag));
        hash = 29_i32.wrapping_mul(hash).wrapping_add(self.delta_x);
        hash = 29_i32.wrapping_mul(hash).wrapping_add(self.delta_y);
        hash
    }
}

impl PartialEq for StraightEdgeRecord {
    fn eq(&self, other: &Self) -> bool {
        self.general_line_flag == other.general_line_flag
            && self.vert_line_flag == other.vert_line_flag
            && self.delta_x == other.delta_x
            && self.delta_y == other.delta_y
    }
}

impl Eq for StraightEdgeRecord {}

impl fmt::Display for StraightEdgeRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[StraightEdgeRecord numBits={}, generalLineFlag={}, vertLineFlag={}, deltaX={}, deltaY={}]",
            self.num_bits, self.general_line_flag, self.vert_line_flag, self.delta_x, self.delta_y
        )
    }
}
