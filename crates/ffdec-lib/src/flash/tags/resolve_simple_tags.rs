// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simple-tag arm group of `resolve_tag_match`
//! (split of `resolve_tag_match.rs` for the layout
//! limit): empty/simple tags resolved through
//! `resolve_empty`/`resolve_with`.

use super::end_tag::EndTag;
use super::frame_label_tag::FrameLabelTag;
use super::free_all_tag::FreeAllTag;
use super::free_character_tag::FreeCharacterTag;
use super::jpeg_tables_tag::JpegTablesTag;
use super::name_character_tag::NameCharacterTag;
use super::paths_are_post_script_tag::PathsArePostScriptTag;
use super::protect_tag::ProtectTag;
use super::remove_object_tag::RemoveObjectTag;
use super::remove_object2_tag::RemoveObject2Tag;
use super::resolved_tag::ResolvedTag;
use super::set_background_color_tag::SetBackgroundColorTag;
use super::show_frame_tag::ShowFrameTag;
use super::sync_frame_tag::SyncFrameTag;
use super::tag_stub::TagStub;
use super::tag_stub_resolution::{finish_remaining, payload_stream, resolve_empty, resolve_with};
use crate::flash::helpers::byte_array_range::ByteArrayRange;

pub(super) fn resolve_simple_tags(stub: &TagStub, data: ByteArrayRange) -> Option<ResolvedTag> {
    match stub.tag.id {
        EndTag::ID => Some(resolve_empty(stub, data, |data| {
            ResolvedTag::End(EndTag::from_data(data))
        })),
        ShowFrameTag::ID => Some(resolve_empty(stub, data, |data| {
            ResolvedTag::ShowFrame(ShowFrameTag::from_data(data))
        })),
        FreeCharacterTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(FreeCharacterTag::from_data(sis, data)?),
            ResolvedTag::FreeCharacter,
        )),
        RemoveObjectTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(RemoveObjectTag::from_data(sis, data)?),
            ResolvedTag::RemoveObject,
        )),
        JpegTablesTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved = ResolvedTag::JpegTables(JpegTablesTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            Some(resolved)
        }
        SetBackgroundColorTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(SetBackgroundColorTag::from_data(sis, data)?),
            ResolvedTag::SetBackgroundColor,
        )),
        ProtectTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(ProtectTag::from_data(sis, data)?),
            ResolvedTag::Protect,
        )),
        PathsArePostScriptTag::ID => Some(resolve_empty(stub, data, |data| {
            ResolvedTag::PathsArePostScript(PathsArePostScriptTag::from_data(data))
        })),
        RemoveObject2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(RemoveObject2Tag::from_data(sis, data)?),
            ResolvedTag::RemoveObject2,
        )),
        SyncFrameTag::ID => Some(resolve_empty(stub, data, |data| {
            ResolvedTag::SyncFrame(SyncFrameTag::from_data(data))
        })),
        FreeAllTag::ID => Some(resolve_empty(stub, data, |data| {
            ResolvedTag::FreeAll(FreeAllTag::from_data(data))
        })),
        NameCharacterTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(NameCharacterTag::from_data(sis, data)?),
            ResolvedTag::NameCharacter,
        )),
        FrameLabelTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(FrameLabelTag::from_data(sis, data)?),
            ResolvedTag::FrameLabel,
        )),
        _ => None,
    }
}
