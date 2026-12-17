// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.TEXGLYPH`
//! (fields + stream constructor).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

/// Texture glyph (Java `TEXGLYPH`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TexGlyph {
    /// UV bounds left (Java `uvBoundsLeft`).
    pub uv_bounds_left: f32,
    /// UV bounds top (Java `uvBoundsTop`).
    pub uv_bounds_top: f32,
    /// UV bounds right (Java `uvBoundsRight`).
    pub uv_bounds_right: f32,
    /// UV bounds bottom (Java `uvBoundsBottom`).
    pub uv_bounds_bottom: f32,
    /// UV origin X (Java `uvOriginX`).
    pub uv_origin_x: f32,
    /// UV origin Y (Java `uvOriginY`).
    pub uv_origin_y: f32,
}

impl TexGlyph {
    /// Constructs from components (Java
    /// six-float constructor).
    #[must_use]
    pub const fn new(
        uv_bounds_left: f32,
        uv_bounds_top: f32,
        uv_bounds_right: f32,
        uv_bounds_bottom: f32,
        uv_origin_x: f32,
        uv_origin_y: f32,
    ) -> Self {
        Self {
            uv_bounds_left,
            uv_bounds_top,
            uv_bounds_right,
            uv_bounds_bottom,
            uv_origin_x,
            uv_origin_y,
        }
    }

    /// From a stream (Java `TEXGLYPH(GFxInputStream)`
    /// constructor: six FLOATs).
    pub fn from_stream(sis: &mut SwfInputStream<'_>) -> Result<Self, EndOfStreamException> {
        Ok(Self {
            uv_bounds_left: sis.read_float()?,
            uv_bounds_top: sis.read_float()?,
            uv_bounds_right: sis.read_float()?,
            uv_bounds_bottom: sis.read_float()?,
            uv_origin_x: sis.read_float()?,
            uv_origin_y: sis.read_float()?,
        })
    }
}
