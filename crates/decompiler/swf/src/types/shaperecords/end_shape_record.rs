// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.shaperecords.EndShapeRecord`.

use std::fmt;

/// End shape record (Java `EndShapeRecord`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EndShapeRecord {
    /// End marker value (Java `endOfShape`, 0).
    pub end_of_shape: i32,
}

impl EndShapeRecord {
    /// X unchanged (Java `changeX`).
    #[must_use]
    pub const fn change_x(&self, x: i32) -> i32 {
        x
    }

    /// Y unchanged (Java `changeY`).
    #[must_use]
    pub const fn change_y(&self, y: i32) -> i32 {
        y
    }

    /// Not a move (Java `isMove`).
    #[must_use]
    pub const fn is_move(&self) -> bool {
        false
    }

    /// Never too large (Java `isTooLarge`).
    #[must_use]
    pub const fn is_too_large(&self) -> bool {
        false
    }

    /// Java `hashCode` chain.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        37_i32.wrapping_mul(7).wrapping_add(self.end_of_shape)
    }
}

impl fmt::Display for EndShapeRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[EndShapeRecord]")
    }
}
