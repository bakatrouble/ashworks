// SPDX-License-Identifier: LGPL-3.0-or-later
//! Character identity/kind dispatch over
//! `ResolvedTag` (Java `instanceof` checks in
//! `XFLConverter`/`CharacterLibraryNames`).

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::character_library_names::{GroupKindTags, LibraryCharKind};

/// Character id of a resolved tag, when it
/// defines one (Java `getCharacterId()`).
#[must_use]
pub fn character_id(tag: &ResolvedTag) -> Option<i32> {
    match tag {
        ResolvedTag::DefineShape(t) => Some(t.shape_id),
        ResolvedTag::DefineShape2(t) => Some(t.shape_id),
        ResolvedTag::DefineShape3(t) => Some(t.shape_id),
        ResolvedTag::DefineShape4(t) => Some(t.shape_id),
        ResolvedTag::DefineMorphShape(t) => Some(t.character_id),
        ResolvedTag::DefineMorphShape2(t) => Some(t.character_id),
        ResolvedTag::DefineSprite(t) => Some(t.sprite_id),
        ResolvedTag::DefineButton(t) => Some(t.button_id),
        ResolvedTag::DefineButton2(t) => Some(t.button_id),
        ResolvedTag::DefineText(t) => Some(t.character_id),
        ResolvedTag::DefineText2(t) => Some(t.character_id),
        ResolvedTag::DefineEditText(t) => Some(t.character_id),
        ResolvedTag::DefineFont(t) => Some(t.font_id),
        ResolvedTag::DefineFont2(t) => Some(t.font_id),
        ResolvedTag::DefineFont3(t) => Some(t.font_id),
        ResolvedTag::DefineFont4(t) => Some(t.font_id),
        ResolvedTag::DefineSound(t) => Some(t.sound_id),
        ResolvedTag::DefineBits(t) => Some(t.character_id),
        ResolvedTag::DefineBitsLossless(t) => Some(t.character_id),
        ResolvedTag::DefineBitsLossless2(t) => Some(t.character_id),
        ResolvedTag::DefineBitsJpeg2(t) => Some(t.character_id),
        ResolvedTag::DefineBitsJpeg3(t) => Some(t.character_id),
        ResolvedTag::DefineBitsJpeg4(t) => Some(t.character_id),
        ResolvedTag::DefineVideoStream(t) => Some(t.character_id),
        ResolvedTag::DefineVideo(t) => Some(t.video_id),
        ResolvedTag::DefineBinaryData(t) => Some(t.character_id),
        _ => None,
    }
}

/// Whether the tag is a shape (Java
/// `ShapeTag`).
#[must_use]
pub const fn is_shape(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineShape(_)
            | ResolvedTag::DefineShape2(_)
            | ResolvedTag::DefineShape3(_)
            | ResolvedTag::DefineShape4(_)
    )
}

/// Shape number for style-array dispatch
/// (Java `ShapeTag.getShapeNum`: DefineShape
/// 1, DefineShape2 2, DefineShape3 3,
/// DefineShape4 4; morph start shapes use
/// their shape num too).
#[must_use]
pub const fn shape_num(tag: &ResolvedTag) -> i32 {
    match tag {
        ResolvedTag::DefineShape2(_) | ResolvedTag::DefineMorphShape2(_) => 2,
        ResolvedTag::DefineShape3(_) => 3,
        ResolvedTag::DefineShape4(_) => 4,
        _ => 1,
    }
}

/// Whether the tag is a morph shape (Java
/// `MorphShapeTag`).
#[must_use]
pub const fn is_morph_shape(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineMorphShape(_) | ResolvedTag::DefineMorphShape2(_)
    )
}

/// Whether the tag is a button (Java
/// `ButtonTag`).
#[must_use]
pub const fn is_button(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineButton(_) | ResolvedTag::DefineButton2(_)
    )
}

/// Whether the tag is a sprite (Java
/// `DefineSpriteTag`).
#[must_use]
pub const fn is_sprite(tag: &ResolvedTag) -> bool {
    matches!(tag, ResolvedTag::DefineSprite(_))
}

/// Whether the tag is an image (Java
/// `ImageTag`).
#[must_use]
pub const fn is_image(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineBits(_)
            | ResolvedTag::DefineBitsLossless(_)
            | ResolvedTag::DefineBitsLossless2(_)
            | ResolvedTag::DefineBitsJpeg2(_)
            | ResolvedTag::DefineBitsJpeg3(_)
            | ResolvedTag::DefineBitsJpeg4(_)
    )
}

/// Whether the tag is a font (Java
/// `FontTag`).
#[must_use]
pub const fn is_font(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineFont(_)
            | ResolvedTag::DefineFont2(_)
            | ResolvedTag::DefineFont3(_)
            | ResolvedTag::DefineFont4(_)
    )
}

/// Glyph count of a font tag (Java
/// `FontTag.getCharacterCount()`).
#[must_use]
#[expect(
    clippy::match_same_arms,
    reason = "per-variant FontTag glyph tables share the count expression"
)]
pub fn font_glyph_count(tag: &ResolvedTag) -> usize {
    match tag {
        ResolvedTag::DefineFont(t) => t.glyph_shape_table.len(),
        ResolvedTag::DefineFont2(t) => t.glyph_shape_table.len(),
        ResolvedTag::DefineFont3(t) => t.glyph_shape_table.len(),
        ResolvedTag::DefineFont4(_) => 0,
        _ => 0,
    }
}

/// Naming kind of a character (Java
/// `CharacterLibraryNames.initialize` kind
/// dispatch, `CharacterLibraryNames.java:100-104`).
#[must_use]
pub const fn library_kind(tag: &ResolvedTag) -> LibraryCharKind {
    if is_image(tag) {
        LibraryCharKind::Image
    } else if matches!(tag, ResolvedTag::DefineSound(_)) {
        LibraryCharKind::Sound
    } else if is_font(tag) {
        LibraryCharKind::Font
    } else {
        LibraryCharKind::Other
    }
}

/// Grouping kind of a character (Java
/// `groupCharacters` dispatch,
/// `CharacterLibraryNames.java:66-88`).
#[must_use]
pub fn group_kind(tag: &ResolvedTag) -> GroupKindTags {
    if is_sprite(tag) {
        GroupKindTags::Sprite
    } else if is_button(tag) {
        GroupKindTags::Button
    } else if is_shape(tag) {
        GroupKindTags::Shape
    } else if is_morph_shape(tag) {
        GroupKindTags::MorphShape
    } else if is_font(tag) {
        GroupKindTags::Font {
            glyph_count: font_glyph_count(tag),
        }
    } else if matches!(tag, ResolvedTag::DefineVideoStream(_)) {
        GroupKindTags::VideoStream
    } else if matches!(tag, ResolvedTag::DefineSound(_)) {
        GroupKindTags::Sound
    } else if is_image(tag) {
        GroupKindTags::Image
    } else {
        GroupKindTags::Other
    }
}

/// Whether the tag is inline text (Java
/// `TextTag`: static or edit text).
#[must_use]
pub const fn is_text(tag: &ResolvedTag) -> bool {
    matches!(
        tag,
        ResolvedTag::DefineText(_) | ResolvedTag::DefineText2(_) | ResolvedTag::DefineEditText(_)
    )
}

/// Whether the tag is a sound (Java
/// `DefineSoundTag` as `SoundTag`).
#[must_use]
pub const fn is_sound(tag: &ResolvedTag) -> bool {
    matches!(tag, ResolvedTag::DefineSound(_))
}
