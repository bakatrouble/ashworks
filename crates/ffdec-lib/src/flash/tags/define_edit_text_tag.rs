// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineEditTextTag`
//! (Java `TextTag`; field layout + conditional
//! reads ported, text-style/export machinery and
//! serialization deferred).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;
use crate::flash::types::rgba::Rgba;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;

/// DefineEditText tag (Java `DefineEditTextTag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "DefineEditText flags byte: hasText/wordWrap/multiline/password/readOnly/hasTextColor bits are independent SWF spec fields read and written in wire order"
)]
#[derive(Debug, Clone)]
pub struct DefineEditTextTag {
    /// Base tag state (Java `TextTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Bounds (Java `bounds`).
    pub bounds: Rect,
    /// Has text flag (Java `hasText`).
    pub has_text: bool,
    /// Word wrap flag (Java `wordWrap`).
    pub word_wrap: bool,
    /// Multiline flag (Java `multiline`).
    pub multiline: bool,
    /// Password flag (Java `password`).
    pub password: bool,
    /// Read-only flag (Java `readOnly`).
    pub read_only: bool,
    /// Has text color flag (Java `hasTextColor`).
    pub has_text_color: bool,
    /// Has max length flag (Java `hasMaxLength`).
    pub has_max_length: bool,
    /// Has font flag (Java `hasFont`).
    pub has_font: bool,
    /// Has font class flag (Java `hasFontClass`).
    pub has_font_class: bool,
    /// Auto-size flag (Java `autoSize`).
    pub auto_size: bool,
    /// Has layout flag (Java `hasLayout`).
    pub has_layout: bool,
    /// No-select flag (Java `noSelect`).
    pub no_select: bool,
    /// Border flag (Java `border`).
    pub border: bool,
    /// Was-static flag (Java `wasStatic`).
    pub was_static: bool,
    /// HTML flag (Java `html`).
    pub html: bool,
    /// Use-outlines flag (Java `useOutlines`).
    pub use_outlines: bool,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Font class (Java `fontClass`).
    pub font_class: Option<String>,
    /// Font height (Java `fontHeight`).
    pub font_height: i32,
    /// Text color (Java `textColor`).
    pub text_color: Option<Rgba>,
    /// Max length (Java `maxLength`).
    pub max_length: i32,
    /// Alignment (Java `align`).
    pub align: i32,
    /// Left margin (Java `leftMargin`).
    pub left_margin: i32,
    /// Right margin (Java `rightMargin`).
    pub right_margin: i32,
    /// Indent (Java `indent`).
    pub indent: i32,
    /// Leading (Java `leading`).
    pub leading: i32,
    /// Variable name (Java `variableName`).
    pub variable_name: String,
    /// Initial text (Java `initialText`).
    pub initial_text: Option<String>,
}

impl DefineEditTextTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 37;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineEditText";

    /// Left align (Java `ALIGN_LEFT`).
    pub const ALIGN_LEFT: i32 = 0;
    /// Right align (Java `ALIGN_RIGHT`).
    pub const ALIGN_RIGHT: i32 = 1;
    /// Center align (Java `ALIGN_CENTER`).
    pub const ALIGN_CENTER: i32 = 2;
    /// Justify align (Java `ALIGN_JUSTIFY`).
    pub const ALIGN_JUSTIFY: i32 = 3;

    /// Fresh tag (Java `(SWF)` constructor via
    /// `TextTag`; field defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            bounds: Rect::default(),
            has_text: false,
            word_wrap: false,
            multiline: false,
            password: false,
            read_only: false,
            has_text_color: false,
            has_max_length: false,
            has_font: false,
            has_font_class: false,
            auto_size: false,
            has_layout: false,
            no_select: false,
            border: false,
            was_static: false,
            html: false,
            use_outlines: false,
            font_id: 0,
            font_class: None,
            font_height: 0,
            text_color: None,
            max_length: 0,
            align: 0,
            left_margin: 0,
            right_margin: 0,
            indent: 0,
            leading: 0,
            variable_name: String::new(),
            initial_text: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; conditional reads in upstream
    /// order — note `fontHeight` follows
    /// `hasFont || hasFontClass` upstream).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let bounds = sis.read_rect()?;
        let has_text = sis.read_ub(1)? == 1;
        let word_wrap = sis.read_ub(1)? == 1;
        let multiline = sis.read_ub(1)? == 1;
        let password = sis.read_ub(1)? == 1;
        let read_only = sis.read_ub(1)? == 1;
        let has_text_color = sis.read_ub(1)? == 1;
        let has_max_length = sis.read_ub(1)? == 1;
        let has_font = sis.read_ub(1)? == 1;
        let has_font_class = sis.read_ub(1)? == 1;
        let auto_size = sis.read_ub(1)? == 1;
        let has_layout = sis.read_ub(1)? == 1;
        let no_select = sis.read_ub(1)? == 1;
        let border = sis.read_ub(1)? == 1;
        let was_static = sis.read_ub(1)? == 1;
        let html = sis.read_ub(1)? == 1;
        let use_outlines = sis.read_ub(1)? == 1;
        let font_id = if has_font { sis.read_ui16()? } else { 0 };
        let font_class = if has_font_class {
            Some(sis.read_string()?)
        } else {
            None
        };
        let font_height = if has_font || has_font_class {
            sis.read_ui16()?
        } else {
            0
        };
        let text_color = if has_text_color {
            Some(sis.read_rgba()?)
        } else {
            None
        };
        let max_length = if has_max_length { sis.read_ui16()? } else { 0 };
        let (align, left_margin, right_margin, indent, leading) = if has_layout {
            (
                sis.read_ui8()?,
                sis.read_ui16()?,
                sis.read_ui16()?,
                sis.read_ui16()?,
                sis.read_si16()?,
            )
        } else {
            (0, 0, 0, 0, 0)
        };
        let variable_name = sis.read_string()?;
        let initial_text = if has_text {
            Some(sis.read_string()?)
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            bounds,
            has_text,
            word_wrap,
            multiline,
            password,
            read_only,
            has_text_color,
            has_max_length,
            has_font,
            has_font_class,
            auto_size,
            has_layout,
            no_select,
            border,
            was_static,
            html,
            use_outlines,
            font_id,
            font_class,
            font_height,
            text_color,
            max_length,
            align,
            left_margin,
            right_margin,
            indent,
            leading,
            variable_name,
            initial_text,
        })
    }

    /// Needed characters/classes (Java
    /// `getNeededCharacters` core: font id/class;
    /// HTML sub-font scan deferred).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(
        &self,
        needed: &mut HashSet<i32, S>,
        needed_classes: &mut HashSet<String, S>,
    ) {
        if self.has_font {
            needed.insert(self.font_id);
        }
        if self.has_font_class
            && let Some(font_class) = &self.font_class
        {
            needed_classes.insert(font_class.clone());
        }
    }
}

impl Default for DefineEditTextTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineEditTextTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineEditTextTag {}

impl CharacterTag for DefineEditTextTag {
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
