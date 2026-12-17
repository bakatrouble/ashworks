// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `resolve_tag_match`: the most
//! recently ported `resolveTag` arms (returns
//! `None` for ids handled by the main match).

use super::character_set_tag::CharacterSetTag;
use super::define_button_cxform_tag::DefineButtonCxformTag;
use super::define_button_sound_tag::DefineButtonSoundTag;
use super::do_action_tag::DoActionTag;
use super::enable_debugger2_tag::EnableDebugger2Tag;
use super::place_object_tag::PlaceObjectTag;
use super::resolved_tag::ResolvedTag;
use super::tag_stub::TagStub;

use super::resolve_helpers::{data_range, resolve_with};

/// Late-batch `resolveTag` arms (Java
/// `SWFInputStream.resolveTag` cases 4, 12, 17,
/// 23, 51, 64).
pub(crate) fn resolve_tag_match_late(stub: &TagStub) -> Option<ResolvedTag> {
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
        _ => None,
    }
}
