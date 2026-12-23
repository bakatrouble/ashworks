// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.PIX24`
//! (PIX24.java:28-65): reserved byte, then
//! red/green/blue bytes.

use std::fmt;

/// 24-bit red, green and blue value (Java
/// `PIX24`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pix24 {
    /// Reserved (Java `reserved`, UI8).
    pub reserved: i32,
    /// Red value (Java `red`, UI8).
    pub red: i32,
    /// Green value (Java `green`, UI8).
    pub green: i32,
    /// Blue value (Java `blue`, UI8).
    pub blue: i32,
}

impl Pix24 {
    /// Fresh value (Java no-arg constructor,
    /// PIX24.java:63-65).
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

impl fmt::Display for Pix24 {
    /// Java `toString` (PIX24.java:56-58).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[PIX24 red:{}, green:{}, blue:{}]",
            self.red, self.green, self.blue
        )
    }
}
