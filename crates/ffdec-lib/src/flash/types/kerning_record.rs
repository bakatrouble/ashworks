// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.KERNINGRECORD`.

/// Kerning record (Java `KERNINGRECORD`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KerningRecord {
    /// First kerning code (Java `fontKerningCode1`).
    pub font_kerning_code1: i32,
    /// Second kerning code (Java `fontKerningCode2`).
    pub font_kerning_code2: i32,
    /// Kerning adjustment (Java
    /// `fontKerningAdjustment`).
    pub font_kerning_adjustment: i32,
}
