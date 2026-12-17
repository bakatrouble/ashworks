// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.ALPHABITMAPDATA`.

/// Alpha bitmap pixel data (Java
/// `ALPHABITMAPDATA`: packed ARGB int pixels).
#[derive(Debug, Clone, Default)]
pub struct AlphaBitmapData {
    /// ARGB pixels (Java `bitmapPixelData`).
    pub bitmap_pixel_data: Vec<i32>,
}
