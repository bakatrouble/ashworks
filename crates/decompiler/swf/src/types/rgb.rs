// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.RGB`.
//! The `java.awt.Color` conversions are deferred
//! (no AWT in the port).

/// RGB color (Java `RGB`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rgb {
    /// Red component (Java `red`).
    pub red: i32,
    /// Green component (Java `green`).
    pub green: i32,
    /// Blue component (Java `blue`).
    pub blue: i32,
}

impl Rgb {
    /// Constructs from components (Java
    /// `(int, int, int)` constructor).
    #[must_use]
    pub const fn new(red: i32, green: i32, blue: i32) -> Self {
        Self { red, green, blue }
    }

    /// Copy constructor equivalent (Java `(RGB)`
    /// constructor).
    #[must_use]
    pub const fn copy_of(other: &Self) -> Self {
        Self {
            red: other.red,
            green: other.green,
            blue: other.blue,
        }
    }

    /// Hex string (Java `toHexRGB`).
    #[must_use]
    pub fn to_hex_rgb(&self) -> String {
        format!(
            "#{}{}{}",
            hex_channel(self.red),
            hex_channel(self.green),
            hex_channel(self.blue)
        )
    }

    /// Packed ARGB int (Java `toInt`).
    #[must_use]
    pub const fn to_int(&self) -> i32 {
        Self::to_int_rgb(self.red, self.green, self.blue)
    }

    /// Packed ARGB int (Java static `toInt`).
    #[must_use]
    pub const fn to_int_rgb(red: i32, green: i32, blue: i32) -> i32 {
        (0xff << 24) | ((red & 0xff) << 16) | ((green & 0xff) << 8) | (blue & 0xff)
    }
}

/// Java `Integer.toHexString` channel with the
/// two-digit zero pad from `toHexRGB`.
pub(crate) fn hex_channel(value: i32) -> String {
    if value < 0 {
        // Java prints the two's-complement form.
        return format!("{:08x}", value.cast_unsigned());
    }
    let hex = format!("{value:x}");
    if hex.len() < 2 {
        format!("0{hex}")
    } else {
        hex
    }
}
