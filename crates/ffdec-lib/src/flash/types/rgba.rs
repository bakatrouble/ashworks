// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.RGBA`
//! (`java.awt.Color` ctor deferred with `Rgb`;
//! `toString` uses the non-hex branch — the
//! `useHexColorFormat` configuration is pending).

use std::fmt;

use super::rgb::{Rgb, hex_channel};

/// RGBA color (Java `RGBA` extends `RGB`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rgba {
    /// Red component (Java `RGB.red`).
    pub red: i32,
    /// Green component (Java `RGB.green`).
    pub green: i32,
    /// Blue component (Java `RGB.blue`).
    pub blue: i32,
    /// Alpha component (Java `alpha`).
    pub alpha: i32,
}

impl Rgba {
    /// Constructs from components (Java
    /// `(int, int, int, int)` constructor).
    #[must_use]
    pub const fn new(red: i32, green: i32, blue: i32, alpha: i32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// From an `Rgb` (Java `RGBA(RGB)` constructor:
    /// alpha 255 when the source is not RGBA).
    #[must_use]
    pub const fn from_rgb(color: &Rgb) -> Self {
        Self {
            red: color.red,
            green: color.green,
            blue: color.blue,
            alpha: 255,
        }
    }

    /// From a packed ARGB int (Java `RGBA(int)`
    /// constructor: alpha from bits 24..32).
    #[must_use]
    pub const fn from_argb_int(rgb: i32) -> Self {
        Self {
            red: (rgb >> 16) & 0xff,
            green: (rgb >> 8) & 0xff,
            blue: rgb & 0xff,
            alpha: (rgb >> 24) & 0xff,
        }
    }

    /// Alpha as float (Java `getAlphaFloat`).
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "Java converts the alpha int to float the same way"
    )]
    pub fn get_alpha_float(&self) -> f32 {
        (self.alpha as f32) / 255.0
    }

    /// `#AARRGGBB` hex string (Java
    /// `toHexARGB`).
    #[must_use]
    pub fn to_hex_argb(&self) -> String {
        format!(
            "#{}{}{}{}",
            hex_channel(self.alpha),
            hex_channel(self.red),
            hex_channel(self.green),
            hex_channel(self.blue)
        )
    }

    /// Parses `#AARRGGBB` (Java `fromHexARGB`,
    /// RGBA.java:119-131; Java throws
    /// `NumberFormatException` on mismatch — the
    /// port returns `None`).
    #[must_use]
    pub fn from_hex_argb(hex: &str) -> Option<Self> {
        let digits = hex.strip_prefix('#')?;
        if digits.len() != 8 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let pair = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
        Some(Self {
            alpha: i32::from(pair(0)?),
            red: i32::from(pair(2)?),
            green: i32::from(pair(4)?),
            blue: i32::from(pair(6)?),
        })
    }

    /// Packed ARGB int (Java `toInt`).
    #[must_use]
    pub const fn to_int(&self) -> i32 {
        Self::to_int_rgba(self.red, self.green, self.blue, self.alpha)
    }

    /// Packed ARGB int (Java static `toInt`).
    #[must_use]
    pub const fn to_int_rgba(red: i32, green: i32, blue: i32, alpha: i32) -> i32 {
        ((alpha & 0xff) << 24) | ((red & 0xff) << 16) | ((green & 0xff) << 8) | (blue & 0xff)
    }

    /// Java `hashCode` chain.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 3;
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.red);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.green);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.blue);
        hash = 97_i32.wrapping_mul(hash).wrapping_add(self.alpha);
        hash
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[RGB red:{}, green:{}, blue:{}, alpha:{}]",
            self.red, self.green, self.blue, self.alpha
        )
    }
}
