// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.TEXTRECORD`.

use crate::flash::types::rgb::Rgb;
use crate::flash::types::rgba::Rgba;

use super::glyph_entry::GlyphEntry;

/// Text record (Java `TEXTRECORD`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "TextRecord style flags byte bits (hasFont/hasColor/hasYOffset/hasXOffset) gate the following glyph data as independent spec fields"
)]
#[derive(Debug, Clone, Default)]
pub struct TextRecord {
    /// Has font flag (Java `styleFlagsHasFont`).
    pub style_flags_has_font: bool,
    /// Has color flag (Java `styleFlagsHasColor`).
    pub style_flags_has_color: bool,
    /// Has Y offset flag (Java `styleFlagsHasYOffset`).
    pub style_flags_has_y_offset: bool,
    /// Has X offset flag (Java `styleFlagsHasXOffset`).
    pub style_flags_has_x_offset: bool,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Text color (Java `textColor`, DefineText).
    pub text_color: Option<Rgb>,
    /// Text color with alpha (Java `textColorA`,
    /// DefineText2).
    pub text_color_a: Option<Rgba>,
    /// X offset (Java `xOffset`).
    pub x_offset: i32,
    /// Y offset (Java `yOffset`).
    pub y_offset: i32,
    /// Text height (Java `textHeight`).
    pub text_height: i32,
    /// Glyph entries (Java `glyphEntries`).
    pub glyph_entries: Vec<GlyphEntry>,
}
