// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.GRADRECORD`
//! (Java `color` is `RGB`; shape-3+ reads widen
//! to `RGBA` — the port stores `RGBA` with alpha
//! 255 for RGB reads, documented widening).

use crate::flash::types::rgba::Rgba;

/// Gradient record (Java `GRADRECORD`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GradRecord {
    /// Ratio (Java `ratio`).
    pub ratio: i32,
    /// RGBA-flag (Java `inShape3`).
    pub in_shape3: bool,
    /// Color (Java `color`).
    pub color: Rgba,
}
