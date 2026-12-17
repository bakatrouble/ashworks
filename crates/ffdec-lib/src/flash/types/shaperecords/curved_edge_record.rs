// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.shaperecords.CurvedEdgeRecord`.

use std::fmt;

use crate::flash::types::rect::{fits_in_ub, get_needed_bits_s};

/// Curved edge record (Java `CurvedEdgeRecord`).
#[derive(Debug, Clone, Default)]
pub struct CurvedEdgeRecord {
    /// Bit count minus 2 (Java `numBits`).
    pub num_bits: i32,
    /// Control delta X (Java `controlDeltaX`).
    pub control_delta_x: i32,
    /// Control delta Y (Java `controlDeltaY`).
    pub control_delta_y: i32,
    /// Anchor delta X (Java `anchorDeltaX`).
    pub anchor_delta_x: i32,
    /// Anchor delta Y (Java `anchorDeltaY`).
    pub anchor_delta_y: i32,
}

impl CurvedEdgeRecord {
    /// Type flag (Java `typeFlag`).
    pub const TYPE_FLAG: bool = true;
    /// Straight flag (Java `straightFlag`).
    pub const STRAIGHT_FLAG: bool = false;
    /// Max num bits (Java `MAX_NUM_BITS`).
    pub const MAX_NUM_BITS: i32 = 15;

    /// X after the edge (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: i32) -> i32 {
        x + (self.control_delta_x + self.anchor_delta_x)
    }

    /// Y after the edge (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: i32) -> i32 {
        y + (self.control_delta_y + self.anchor_delta_y)
    }

    /// Reverses the edge (Java `flip`: control and
    /// anchor swap with negation).
    pub fn flip(&mut self) {
        let tmp = self.control_delta_x;
        self.control_delta_x = -self.anchor_delta_x;
        self.anchor_delta_x = -tmp;
        let tmp = self.control_delta_y;
        self.control_delta_y = -self.anchor_delta_y;
        self.anchor_delta_y = -tmp;
        self.calculate_bits();
    }

    /// Is a move (Java `isMove`: true).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        true
    }

    /// Recomputes `numBits` (Java `calculateBits`).
    pub fn calculate_bits(&mut self) {
        self.num_bits = get_needed_bits_s(&[
            self.control_delta_x,
            self.control_delta_y,
            self.anchor_delta_x,
            self.anchor_delta_y,
        ]) - 2;
        if self.num_bits < 0 {
            self.num_bits = 0;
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
        let mut hash: i32 = 3;
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.control_delta_x);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.control_delta_y);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.anchor_delta_x);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.anchor_delta_y);
        hash
    }
}

impl PartialEq for CurvedEdgeRecord {
    fn eq(&self, other: &Self) -> bool {
        self.control_delta_x == other.control_delta_x
            && self.control_delta_y == other.control_delta_y
            && self.anchor_delta_x == other.anchor_delta_x
            && self.anchor_delta_y == other.anchor_delta_y
    }
}

impl Eq for CurvedEdgeRecord {}

impl fmt::Display for CurvedEdgeRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[CurvedEdgeRecord numBits={}, controlDeltaX={}, controlDeltaY={}, anchorDeltaX={}. anchorDeltaY={}]",
            self.num_bits,
            self.control_delta_x,
            self.control_delta_y,
            self.anchor_delta_x,
            self.anchor_delta_y
        )
    }
}
