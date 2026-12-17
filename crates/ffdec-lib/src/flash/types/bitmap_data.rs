// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.BITMAPDATA`.

/// Bitmap pixel data (Java `BITMAPDATA`:
/// packed PIX15/PIX24 int pixels).
#[derive(Debug, Clone, Default)]
pub struct BitmapData {
    /// PIX15 pixels (Java `bitmapPixelDataPix15`).
    pub bitmap_pixel_data_pix15: Vec<i32>,
    /// PIX24 pixels (Java `bitmapPixelDataPix24`).
    pub bitmap_pixel_data_pix24: Vec<i32>,
}
