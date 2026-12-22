// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineFont2Tag`
//! (Java `FontTag`; offset-table seek shape reads
//! and layout tables, serialization deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::kerning_record::KerningRecord;
use crate::flash::types::lang_code::LangCode;
use crate::flash::types::rect::Rect;
use crate::flash::types::shape::Shape;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;

/// DefineFont2 tag (Java `DefineFont2Tag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "DefineFont2 flags word (hasLayout/shiftJIS/smallText/ANSI/wideOffsets/wideCodes/italic/bold) bits are independent spec fields"
)]
#[derive(Debug, Clone)]
pub struct DefineFont2Tag {
    /// Base tag state (Java `FontTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Font id (Java `fontID`).
    pub font_id: i32,
    /// Has-layout flag (Java `fontFlagsHasLayout`).
    pub font_flags_has_layout: bool,
    /// Shift-JIS flag (Java `fontFlagsShiftJIS`).
    pub font_flags_shift_jis: bool,
    /// Small-text flag (Java `fontFlagsSmallText`).
    pub font_flags_small_text: bool,
    /// ANSI flag (Java `fontFlagsANSI`).
    pub font_flags_ansi: bool,
    /// Wide-offsets flag (Java `fontFlagsWideOffsets`).
    pub font_flags_wide_offsets: bool,
    /// Wide-codes flag (Java `fontFlagsWideCodes`).
    pub font_flags_wide_codes: bool,
    /// Italic flag (Java `fontFlagsItalic`).
    pub font_flags_italic: bool,
    /// Bold flag (Java `fontFlagsBold`).
    pub font_flags_bold: bool,
    /// Language code (Java `languageCode`).
    pub language_code: LangCode,
    /// Font name (Java `fontName`, netstring).
    pub font_name: String,
    /// Glyph shapes (Java `glyphShapeTable`).
    pub glyph_shape_table: Vec<Shape>,
    /// Code table (Java `codeTable`).
    pub code_table: Vec<i32>,
    /// Font ascent (Java `fontAscent`).
    pub font_ascent: i32,
    /// Font descent (Java `fontDescent`).
    pub font_descent: i32,
    /// Font leading (Java `fontLeading`).
    pub font_leading: i32,
    /// Advance table (Java `fontAdvanceTable`).
    pub font_advance_table: Vec<i32>,
    /// Bounds table (Java `fontBoundsTable`).
    pub font_bounds_table: Vec<Rect>,
    /// Kerning table (Java `fontKerningTable`).
    pub font_kerning_table: Vec<KerningRecord>,
    /// Stripped-shapes flag (Java `strippedShapes`).
    pub stripped_shapes: bool,
}

/// Offset-table phase shared by the DefineFont2/3
/// parsers: reads glyph offsets (or detects stripped
/// shapes) plus the code-table offset.
pub(crate) fn read_font_offset_table(
    sis: &mut SwfInputStream<'_>,
    num_glyphs: i32,
    wide_offsets: bool,
    has_layout: bool,
) -> Result<(bool, Vec<i64>, i64), EndOfStreamException> {
    let mut stripped_shapes = false;
    let mut offset_table: Vec<i64> = Vec::new();
    if num_glyphs > 0 {
        let offset0 = if wide_offsets {
            sis.read_ui32()?
        } else {
            i64::from(sis.read_ui16()?)
        };
        if offset0 == 0 {
            stripped_shapes = true;
        } else {
            offset_table.push(offset0);
            for _ in 1..num_glyphs {
                offset_table.push(if wide_offsets {
                    sis.read_ui32()?
                } else {
                    i64::from(sis.read_ui16()?)
                });
            }
        }
    }
    let mut code_table_offset: i64 = 0;
    if num_glyphs > 0 || has_layout {
        code_table_offset = if wide_offsets {
            sis.read_ui32()?
        } else {
            i64::from(sis.read_ui16()?)
        };
    }
    Ok((stripped_shapes, offset_table, code_table_offset))
}

impl DefineFont2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 48;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFont2";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `FontTag`; empty tables).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            font_id: 0,
            font_flags_has_layout: false,
            font_flags_shift_jis: false,
            font_flags_small_text: false,
            font_flags_ansi: false,
            font_flags_wide_offsets: false,
            font_flags_wide_codes: false,
            font_flags_italic: false,
            font_flags_bold: false,
            language_code: LangCode::default(),
            font_name: String::new(),
            glyph_shape_table: Vec::new(),
            code_table: Vec::new(),
            font_ascent: 0,
            font_descent: 0,
            font_leading: 0,
            font_advance_table: Vec::new(),
            font_bounds_table: Vec::new(),
            font_kerning_table: Vec::new(),
            stripped_shapes: false,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; offset-table seeks mirror
    /// upstream, including the stripped-shapes
    /// special case).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let font_flags_has_layout = sis.read_ub(1)? == 1;
        let font_flags_shift_jis = sis.read_ub(1)? == 1;
        let font_flags_small_text = sis.read_ub(1)? == 1;
        let font_flags_ansi = sis.read_ub(1)? == 1;
        let font_flags_wide_offsets = sis.read_ub(1)? == 1;
        let font_flags_wide_codes = sis.read_ub(1)? == 1;
        let font_flags_italic = sis.read_ub(1)? == 1;
        let font_flags_bold = sis.read_ub(1)? == 1;
        let language_code = sis.read_lang_code()?;
        let font_name = sis.read_net_string()?;
        let num_glyphs = sis.read_ui16()?;
        let pos = sis.get_pos();
        let (stripped_shapes, offset_table, code_table_offset) = read_font_offset_table(
            sis,
            num_glyphs,
            font_flags_wide_offsets,
            font_flags_has_layout,
        )?;
        let mut glyph_shape_table: Vec<Shape> = Vec::new();
        if stripped_shapes {
            for _ in 0..num_glyphs.max(0) {
                glyph_shape_table.push(Shape::default());
            }
        } else {
            for offset in &offset_table {
                sis.seek(pos + *offset);
                glyph_shape_table.push(sis.read_shape(1, false)?);
            }
        }
        sis.seek(pos + code_table_offset);
        let mut code_table: Vec<i32> = Vec::new();
        for _ in 0..num_glyphs.max(0) {
            code_table.push(if font_flags_wide_codes {
                sis.read_ui16()?
            } else {
                sis.read_ui8()?
            });
        }
        let (font_ascent, font_descent, font_leading) = if font_flags_has_layout {
            (sis.read_ui16()?, sis.read_ui16()?, sis.read_si16()?)
        } else {
            (0, 0, 0)
        };
        let mut font_advance_table: Vec<i32> = Vec::new();
        let mut font_bounds_table: Vec<Rect> = Vec::new();
        let mut font_kerning_table: Vec<KerningRecord> = Vec::new();
        if font_flags_has_layout {
            for _ in 0..num_glyphs.max(0) {
                font_advance_table.push(sis.read_ui16()?);
            }
            for _ in 0..num_glyphs.max(0) {
                font_bounds_table.push(sis.read_rect()?);
            }
            if sis.available() > 0 {
                let kerning_count = sis.read_ui16()?;
                for _ in 0..kerning_count.max(0) {
                    font_kerning_table.push(sis.read_kerning_record(font_flags_wide_codes)?);
                }
            }
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            font_id,
            font_flags_has_layout,
            font_flags_shift_jis,
            font_flags_small_text,
            font_flags_ansi,
            font_flags_wide_offsets,
            font_flags_wide_codes,
            font_flags_italic,
            font_flags_bold,
            language_code,
            font_name,
            glyph_shape_table,
            code_table,
            font_ascent,
            font_descent,
            font_leading,
            font_advance_table,
            font_bounds_table,
            font_kerning_table,
            stripped_shapes,
        })
    }
}

impl Default for DefineFont2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFont2Tag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFont2Tag {}

impl CharacterTag for DefineFont2Tag {
    fn export_name(&self) -> &Option<String> {
        &self.export_name
    }

    fn export_name_mut(&mut self) -> &mut Option<String> {
        &mut self.export_name
    }

    fn class_names(&self) -> &Vec<String> {
        &self.class_names
    }

    fn class_names_mut(&mut self) -> &mut Vec<String> {
        &mut self.class_names
    }
}
