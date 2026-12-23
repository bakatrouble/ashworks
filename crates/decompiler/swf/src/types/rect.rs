// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.RECT`.
//! The bit-count helpers are the `SWFOutputStream`
//! statics Java's `calculateBits` delegates to
//! (`getNeededBitsS`/`enlargeBitCountS`/`fitsInUB`),
//! ported here with their Java line citations.
//! `java.awt.Point` corners port as `(i32, i32)`
//! tuples (no AWT in the port).

use std::fmt;

/// Rectangle in twips (Java `RECT`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    /// X minimum position in twips (Java `Xmin`).
    pub x_min: i32,
    /// X maximum position in twips (Java `Xmax`).
    pub x_max: i32,
    /// Y minimum position in twips (Java `Ymin`).
    pub y_min: i32,
    /// Y maximum position in twips (Java `Ymax`).
    pub y_max: i32,
    /// Number of bits (Java `nbits`, calculated).
    pub nbits: i32,
}

impl Rect {
    /// Constructs from corners (Java constructor).
    #[must_use]
    pub const fn new(x_min: i32, x_max: i32, y_min: i32, y_max: i32) -> Self {
        Self {
            x_min,
            x_max,
            y_min,
            y_max,
            nbits: 0,
        }
    }

    /// Gets width (Java `getWidth`).
    #[must_use]
    pub const fn get_width(&self) -> i32 {
        if self.x_max - self.x_min < 0 {
            0
        } else {
            self.x_max - self.x_min
        }
    }

    /// Gets height (Java `getHeight`).
    #[must_use]
    pub const fn get_height(&self) -> i32 {
        if self.y_max - self.y_min < 0 {
            0
        } else {
            self.y_max - self.y_min
        }
    }

    /// Top-left corner (Java `getTopLeft`; `Point`
    /// ports as a tuple).
    #[must_use]
    pub const fn get_top_left(&self) -> (i32, i32) {
        (self.x_min, self.y_min)
    }

    /// Bottom-right corner (Java `getBottomRight`).
    #[must_use]
    pub const fn get_bottom_right(&self) -> (i32, i32) {
        (self.x_max, self.y_max)
    }

    /// Calculates number of bits needed to store
    /// this RECT (Java `calculateBits`).
    pub fn calculate_bits(&mut self) {
        self.nbits = get_needed_bits_s(&[self.x_min, self.x_max, self.y_min, self.y_max]);
    }

    /// Checks if this RECT is too large for 5 bits
    /// (Java `isTooLarge`).
    pub fn is_too_large(&mut self) -> bool {
        self.calculate_bits();
        !fits_in_ub(5, i64::from(self.nbits))
    }
}

impl fmt::Display for Rect {
    /// Java `RECT.toString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[RECT x={} to {}, y={} to {}]",
            self.x_min, self.x_max, self.y_min, self.y_max
        )
    }
}

/// Java `SWFOutputStream.getNeededBitsS(int)` (private
/// single-value form, line 714): bits to represent
/// the magnitude plus a sign bit.
fn get_needed_bits_s_single(value: i32) -> i32 {
    let mut counter: i32 = 32;
    let mut mask: u32 = 0x8000_0000;
    let val = value.unsigned_abs();
    while (val & mask) == 0 && counter > 0 {
        mask >>= 1;
        counter -= 1;
    }
    counter + 1
}

/// Java `SWFOutputStream.enlargeBitCountS` (line 821).
fn enlarge_bit_count_s(current_bit_count: i32, value: i32) -> i32 {
    if value == 0 {
        return current_bit_count;
    }
    let needed_new = get_needed_bits_s_single(value);
    if needed_new > current_bit_count {
        needed_new
    } else {
        current_bit_count
    }
}

/// Java `SWFOutputStream.getNeededBitsS(int, int...)`
/// (line 731).
pub(crate) fn get_needed_bits_s(values: &[i32]) -> i32 {
    let mut n_bits: i32 = 0;
    for value in values {
        n_bits = enlarge_bit_count_s(n_bits, *value);
    }
    n_bits
}

/// Java `SWFOutputStream.fitsInUB` (line 590).
pub(crate) fn fits_in_ub(n_bits: i32, value: i64) -> bool {
    let max = (1i64 << n_bits) - 1;
    value >= 0 && value <= max
}
