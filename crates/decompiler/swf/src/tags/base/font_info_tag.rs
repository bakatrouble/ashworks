// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.FontInfoTag`
//! (Java abstract class over `Tag`): the `fontID`
//! storage contract plus the abstract accessors
//! concrete font-info tags implement.

use std::collections::HashMap;

use super::character_modifier::CharacterModifier;

/// Font-info base behavior (Java abstract
/// `FontInfoTag` class, core).
pub trait FontInfoTag: CharacterModifier {
    /// Font id storage (Java `fontID`).
    fn font_id(&self) -> i32;

    /// Font id storage mutably.
    fn set_font_id(&mut self, font_id: i32);

    /// Code table (Java `getCodeTable`).
    fn get_code_table(&self) -> &Vec<i32>;

    /// Inserts a code-table character (Java
    /// `addFontCharacter`).
    fn add_font_character(&mut self, index: i32, character: i32);

    /// Removes a code-table character (Java
    /// `removeFontCharacter`).
    fn remove_font_character(&mut self, index: i32);

    /// Font name (Java `getFontName`).
    fn get_font_name(&self) -> &str;

    /// Bold flag (Java `getFontFlagsBold`).
    fn get_font_flags_bold(&self) -> bool;

    /// Sets bold flag (Java `setFontFlagsBold`).
    fn set_font_flags_bold(&mut self, value: bool);

    /// Italic flag (Java `getFontFlagsItalic`).
    fn get_font_flags_italic(&self) -> bool;

    /// Sets italic flag (Java `setFontFlagsItalic`).
    fn set_font_flags_italic(&mut self, value: bool);

    /// Shift-JIS flag (Java `isShiftJIS`).
    fn is_shift_jis(&self) -> bool;

    /// ANSI flag (Java `isAnsi`).
    fn is_ansi(&self) -> bool;

    /// Name properties (Java base
    /// `getNameProperties`: `fid`).
    fn font_info_name_properties(&self, base: &HashMap<String, String>) -> HashMap<String, String> {
        let mut ret = base.clone();
        ret.insert("fid".to_string(), self.font_id().to_string());
        ret
    }
}
