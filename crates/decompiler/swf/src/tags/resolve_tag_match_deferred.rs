// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `resolve_tag_match`: the most
//! recently ported `resolveTag` arms (returns
//! `None` for ids handled by the main match).

use super::character_set_tag::CharacterSetTag;
use super::define_button_cxform_tag::DefineButtonCxformTag;
use super::define_button_sound_tag::DefineButtonSoundTag;
use super::define_button_tag::DefineButtonTag;
use super::define_button2_tag::DefineButton2Tag;
use super::define_edit_text_tag::DefineEditTextTag;
use super::define_font_info_tag::DefineFontInfoTag;
use super::define_font_tag::DefineFontTag;
use super::define_font2_tag::DefineFont2Tag;
use super::define_font3_tag::DefineFont3Tag;
use super::define_font4_tag::DefineFont4Tag;
use super::define_morph_shape_tag::DefineMorphShapeTag;
use super::define_morph_shape2_tag::DefineMorphShape2Tag;
use super::define_shape_tag::DefineShapeTag;
use super::define_shape2_tag::DefineShape2Tag;
use super::define_shape3_tag::DefineShape3Tag;
use super::define_shape4_tag::DefineShape4Tag;
use super::define_sprite_tag::DefineSpriteTag;
use super::define_text_format_tag::DefineTextFormatTag;
use super::define_text_tag::DefineTextTag;
use super::define_text2_tag::DefineText2Tag;
use super::do_action_tag::DoActionTag;
use super::enable_debugger2_tag::EnableDebugger2Tag;
use super::place_object_tag::PlaceObjectTag;
use super::place_object2_tag::PlaceObject2Tag;
use super::place_object3_tag::PlaceObject3Tag;
use super::place_object4_tag::PlaceObject4Tag;
use super::resolved_tag::ResolvedTag;
use super::tag_stub::TagStub;

use super::tag_stub_resolution::{data_range, resolve_with};

/// Late-batch `resolveTag` arms (Java
/// `SWFInputStream.resolveTag` cases 2, 4, 7, 10, 12,
/// 11, 13, 17, 22, 23, 26, 32, 33, 34, 37, 39, 42, 46, 48, 51, 64, 70, 75, 83, 84, 91, 94).
pub(crate) fn resolve_tag_match_deferred(stub: &TagStub) -> Option<ResolvedTag> {
    let data = data_range(stub);
    match stub.tag.id {
        PlaceObjectTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceObjectTag::from_data(sis, data)?),
            ResolvedTag::PlaceObject,
        )),
        DoActionTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DoActionTag::from_data(sis, data)?),
            ResolvedTag::DoAction,
        )),
        DefineButtonSoundTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButtonSoundTag::from_data(sis, data)?),
            ResolvedTag::DefineButtonSound,
        )),
        DefineButtonCxformTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButtonCxformTag::from_data(sis, data)?),
            ResolvedTag::DefineButtonCxform,
        )),
        CharacterSetTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(CharacterSetTag::from_data(sis, data)?),
            ResolvedTag::CharacterSet,
        )),
        EnableDebugger2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(EnableDebugger2Tag::from_data(sis, data)?),
            ResolvedTag::EnableDebugger2,
        )),
        PlaceObject2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceObject2Tag::from_data(sis, data)?),
            ResolvedTag::PlaceObject2,
        )),
        DefineTextFormatTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineTextFormatTag::from_data(sis, data)?),
            ResolvedTag::DefineTextFormat,
        )),
        DefineFontInfoTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontInfoTag::from_data(sis, data)?),
            ResolvedTag::DefineFontInfo,
        )),
        PlaceObject3Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceObject3Tag::from_data(sis, data)?),
            ResolvedTag::PlaceObject3,
        )),
        PlaceObject4Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceObject4Tag::from_data(sis, data)?),
            ResolvedTag::PlaceObject4,
        )),
        DefineButtonTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButtonTag::from_data(sis, data)?),
            ResolvedTag::DefineButton,
        )),
        DefineButton2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButton2Tag::from_data(sis, data)?),
            ResolvedTag::DefineButton2,
        )),
        DefineShapeTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineShapeTag::from_data(sis, data)?),
            ResolvedTag::DefineShape,
        )),
        DefineShape2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineShape2Tag::from_data(sis, data)?),
            ResolvedTag::DefineShape2,
        )),
        _ => resolve_tag_match_remaining_arms(stub),
    }
}

/// Remaining late-batch `resolveTag` arms.
fn resolve_tag_match_remaining_arms(stub: &TagStub) -> Option<ResolvedTag> {
    let data = data_range(stub);
    match stub.tag.id {
        DefineShape3Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineShape3Tag::from_data(sis, data)?),
            ResolvedTag::DefineShape3,
        )),
        DefineShape4Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineShape4Tag::from_data(sis, data)?),
            ResolvedTag::DefineShape4,
        )),
        DefineMorphShapeTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineMorphShapeTag::from_data(sis, data)?),
            ResolvedTag::DefineMorphShape,
        )),
        DefineMorphShape2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineMorphShape2Tag::from_data(sis, data)?),
            ResolvedTag::DefineMorphShape2,
        )),
        DefineTextTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineTextTag::from_data(sis, data)?),
            ResolvedTag::DefineText,
        )),
        DefineText2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineText2Tag::from_data(sis, data)?),
            ResolvedTag::DefineText2,
        )),
        DefineEditTextTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineEditTextTag::from_data(sis, data)?),
            ResolvedTag::DefineEditText,
        )),
        DefineFontTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontTag::from_data(sis, data)?),
            ResolvedTag::DefineFont,
        )),
        DefineFont2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFont2Tag::from_data(sis, data)?),
            ResolvedTag::DefineFont2,
        )),
        DefineFont3Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFont3Tag::from_data(sis, data)?),
            ResolvedTag::DefineFont3,
        )),
        DefineFont4Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFont4Tag::from_data(sis, data)?),
            ResolvedTag::DefineFont4,
        )),
        DefineSpriteTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineSpriteTag::from_data(sis, data)?),
            ResolvedTag::DefineSprite,
        )),
        _ => None,
    }
}
