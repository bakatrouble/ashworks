// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.PIX15`
//! (PIX15.java:28-61): reserved bit, then 5-bit
//! red/green/blue channels.

/// 15-bit red, green and blue value (Java
/// `PIX15`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pix15 {
    /// Reserved (Java `reserved`, UB[1]).
    pub reserved: i32,
    /// Red value (Java `red`, UB[5]).
    pub red: i32,
    /// Green value (Java `green`, UB[5]).
    pub green: i32,
    /// Blue value (Java `blue`, UB[5]).
    pub blue: i32,
}

impl Pix15 {
    /// Fresh value (Java no-arg constructor,
    /// PIX15.java:58-60).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            reserved: 0,
            red: 0,
            green: 0,
            blue: 0,
        }
    }
}
