// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.text.format.ControlTextFormatRecord`
//! (fields + type/style/script/align constants;
//! `color` defaults to black like the Java field
//! initializer `new RGBA(Color.BLACK)`).

use crate::flash::types::rgba::Rgba;

/// Control text-format record (Java
/// `ControlTextFormatRecord`).
#[derive(Debug, Clone, PartialEq)]
pub struct ControlTextFormatRecord {
    /// Record type (Java `type`).
    pub record_type: i32,
    /// Style flags (Java `style`).
    pub style: i32,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Font height (Java `fontHeight`).
    pub font_height: i32,
    /// Color (Java `color`, default black).
    pub color: Rgba,
    /// Script (Java `script`).
    pub script: i32,
    /// Kerning (Java `kerning`).
    pub kerning: i32,
    /// Alignment (Java `align`).
    pub align: i32,
    /// Indent (Java `indent`).
    pub indent: i32,
    /// Left margin (Java `leftMargin`).
    pub left_margin: i32,
    /// Right margin (Java `rightMargin`).
    pub right_margin: i32,
    /// Line space (Java `lineSpace`).
    pub line_space: i32,
}

impl ControlTextFormatRecord {
    /// Style type (Java `TYPE_STYLE`).
    pub const TYPE_STYLE: i32 = 0;
    /// Font id type (Java `TYPE_FONT_ID`).
    pub const TYPE_FONT_ID: i32 = 1;
    /// Font height type (Java `TYPE_FONT_HEIGHT`).
    pub const TYPE_FONT_HEIGHT: i32 = 2;
    /// Color type (Java `TYPE_COLOR`).
    pub const TYPE_COLOR: i32 = 3;
    /// Script type (Java `TYPE_SCRIPT`).
    pub const TYPE_SCRIPT: i32 = 4;
    /// Kerning type (Java `TYPE_KERNING`).
    pub const TYPE_KERNING: i32 = 5;
    /// Align type (Java `TYPE_ALIGN`).
    pub const TYPE_ALIGN: i32 = 8;
    /// Indent type (Java `TYPE_INDENT`).
    pub const TYPE_INDENT: i32 = 9;
    /// Left margin type (Java `TYPE_LEFT_MARGIN`).
    pub const TYPE_LEFT_MARGIN: i32 = 10;
    /// Right margin type (Java `TYPE_RIGHT_MARGIN`).
    pub const TYPE_RIGHT_MARGIN: i32 = 11;
    /// Line space type (Java `TYPE_LINE_SPACE`).
    pub const TYPE_LINE_SPACE: i32 = 12;

    /// Normal style (Java `STYLE_NORMAL`).
    pub const STYLE_NORMAL: i32 = 0;
    /// Bold style (Java `STYLE_BOLD`).
    pub const STYLE_BOLD: i32 = 1;
    /// Italic style (Java `STYLE_ITALIC`).
    pub const STYLE_ITALIC: i32 = 2;

    /// Normal script (Java `SCRIPT_NORMAL`).
    pub const SCRIPT_NORMAL: i32 = 0;
    /// Superscript (Java `SCRIPT_SUPERSCRIPT`).
    pub const SCRIPT_SUPERSCRIPT: i32 = 1;
    /// Subscript (Java `SCRIPT_SUBSCRIPT`).
    pub const SCRIPT_SUBSCRIPT: i32 = 2;

    /// Left align (Java `ALIGN_LEFT`).
    pub const ALIGN_LEFT: i32 = 0;
    /// Right align (Java `ALIGN_RIGHT`).
    pub const ALIGN_RIGHT: i32 = 1;
    /// Center align (Java `ALIGN_CENTER`).
    pub const ALIGN_CENTER: i32 = 2;
    /// Justify align (Java `ALIGN_JUSTIFY`).
    pub const ALIGN_JUSTIFY: i32 = 3;

    /// Fresh record (Java field defaults; `color`
    /// black from `new RGBA(Color.BLACK)`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            record_type: 0,
            style: 0,
            font_id: 0,
            font_height: 0,
            color: Rgba::new(0, 0, 0, 255),
            script: 0,
            kerning: 0,
            align: 0,
            indent: 0,
            left_margin: 0,
            right_margin: 0,
            line_space: 0,
        }
    }

    /// Record id (Java `getFormatRecordId`:
    /// `0x80 + type`).
    #[must_use]
    pub const fn get_format_record_id(&self) -> i32 {
        0x80 + self.record_type
    }
}

impl Default for ControlTextFormatRecord {
    fn default() -> Self {
        Self::new()
    }
}
