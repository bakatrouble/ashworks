// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (growing) of `SWFInputStream.resolveTag`:
//! dispatch on tag id to the ported concrete
//! classes, falling back to `UnknownTag` (the Java
//! default branch). Unported ids resolve as
//! `Unknown` until their slices land — the switch
//! grows id by id, mirroring upstream ordering.
//!
//! Java runs the concrete constructor over the
//! payload stream and then captures any unread
//! remainder into `remainingData`; the port keeps
//! that via `finish_remaining`. Java catches
//! constructor exceptions in `readTagList` and
//! falls back to the stub; the port's `Error`
//! variant carries it (documented).

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::end_tag::EndTag;
use super::free_all_tag::FreeAllTag;
use super::free_character_tag::FreeCharacterTag;
use super::jpeg_tables_tag::JpegTablesTag;
use super::paths_are_post_script_tag::PathsArePostScriptTag;
use super::protect_tag::ProtectTag;
use super::remove_object_tag::RemoveObjectTag;
use super::set_background_color_tag::SetBackgroundColorTag;
use super::show_frame_tag::ShowFrameTag;
use super::sync_frame_tag::SyncFrameTag;
use super::tag::Tag;
use super::tag_stub::TagStub;
use super::unknown_tag::UnknownTag;

/// Resolved tag (Java `resolveTag` return).
#[derive(Debug, Clone)]
pub enum ResolvedTag {
    /// End tag (id 0).
    End(EndTag),
    /// ShowFrame tag (id 1).
    ShowFrame(ShowFrameTag),
    /// FreeCharacter tag (id 3).
    FreeCharacter(FreeCharacterTag),
    /// RemoveObject tag (id 5).
    RemoveObject(RemoveObjectTag),
    /// JPEGTables tag (id 8).
    JpegTables(JpegTablesTag),
    /// SetBackgroundColor tag (id 9).
    SetBackgroundColor(SetBackgroundColorTag),
    /// Protect tag (id 24).
    Protect(ProtectTag),
    /// PathsArePostScript tag (id 25).
    PathsArePostScript(PathsArePostScriptTag),
    /// SyncFrame tag (id 29).
    SyncFrame(SyncFrameTag),
    /// FreeAll tag (id 31).
    FreeAll(FreeAllTag),
    /// Constructor failed; stub preserved (Java
    /// `TagStub("Error")` fallback).
    Error(TagStub),
    /// Fallback for unported ids.
    Unknown(UnknownTag),
}

impl ResolvedTag {
    /// Base tag state.
    #[must_use]
    pub fn tag(&self) -> &Tag {
        match self {
            Self::End(tag) => &tag.tag,
            Self::ShowFrame(tag) => &tag.tag,
            Self::FreeCharacter(tag) => &tag.tag,
            Self::RemoveObject(tag) => &tag.tag,
            Self::JpegTables(tag) => &tag.tag,
            Self::SetBackgroundColor(tag) => &tag.tag,
            Self::Protect(tag) => &tag.tag,
            Self::PathsArePostScript(tag) => &tag.tag,
            Self::SyncFrame(tag) => &tag.tag,
            Self::FreeAll(tag) => &tag.tag,
            Self::Error(stub) => &stub.tag,
            Self::Unknown(tag) => &tag.tag,
        }
    }

    /// Mutable base tag state.
    pub fn tag_mut(&mut self) -> &mut Tag {
        match self {
            Self::End(tag) => &mut tag.tag,
            Self::ShowFrame(tag) => &mut tag.tag,
            Self::FreeCharacter(tag) => &mut tag.tag,
            Self::RemoveObject(tag) => &mut tag.tag,
            Self::JpegTables(tag) => &mut tag.tag,
            Self::SetBackgroundColor(tag) => &mut tag.tag,
            Self::Protect(tag) => &mut tag.tag,
            Self::PathsArePostScript(tag) => &mut tag.tag,
            Self::SyncFrame(tag) => &mut tag.tag,
            Self::FreeAll(tag) => &mut tag.tag,
            Self::Error(stub) => &mut stub.tag,
            Self::Unknown(tag) => &mut tag.tag,
        }
    }
}

/// Original range of the stub (empty fallback for
/// manually built stubs without one).
fn data_range(stub: &TagStub) -> ByteArrayRange {
    stub.tag
        .original_range
        .clone()
        .unwrap_or_else(ByteArrayRange::empty)
}

/// Payload stream over the shared array (Java
/// `tag.getDataStream()`).
fn payload_stream(stub: &TagStub) -> SwfInputStream<'_> {
    let array: &[u8] = stub
        .tag
        .original_range
        .as_ref()
        .map_or(&[][..], ByteArrayRange::get_array);
    stub.data_stream(array)
}

/// Java remainder capture after the concrete
/// constructor: unread payload becomes
/// `remainingData`.
fn finish_remaining(stub: &TagStub, tag: &mut Tag, stream: &SwfInputStream<'_>) {
    let remaining = stream.available();
    if remaining > 0
        && let Some(payload) = stub.payload_range()
    {
        let consumed = i64::try_from(stub.data_length).unwrap_or(i64::MAX) - remaining;
        tag.remaining_data = Some(payload.get_sub_range(
            usize::try_from(consumed).unwrap_or(0),
            usize::try_from(remaining).unwrap_or(0),
        ));
    }
}

/// Resolves one stub (Java `resolveTag` switch,
/// ported prefix).
#[must_use]
pub fn resolve_tag(stub: &TagStub) -> ResolvedTag {
    let data = data_range(stub);
    match stub.tag.id {
        EndTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved = ResolvedTag::End(EndTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        ShowFrameTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved = ResolvedTag::ShowFrame(ShowFrameTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        FreeCharacterTag::ID => {
            let mut stream = payload_stream(stub);
            match FreeCharacterTag::from_data(&mut stream, data) {
                Ok(concrete) => {
                    let mut resolved = ResolvedTag::FreeCharacter(concrete);
                    finish_remaining(stub, resolved.tag_mut(), &stream);
                    resolved
                }
                Err(_) => ResolvedTag::Error(stub.clone()),
            }
        }
        RemoveObjectTag::ID => {
            let mut stream = payload_stream(stub);
            match RemoveObjectTag::from_data(&mut stream, data) {
                Ok(concrete) => {
                    let mut resolved = ResolvedTag::RemoveObject(concrete);
                    finish_remaining(stub, resolved.tag_mut(), &stream);
                    resolved
                }
                Err(_) => ResolvedTag::Error(stub.clone()),
            }
        }
        JpegTablesTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved = ResolvedTag::JpegTables(JpegTablesTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        SetBackgroundColorTag::ID => {
            let mut stream = payload_stream(stub);
            match SetBackgroundColorTag::from_data(&mut stream, data) {
                Ok(concrete) => {
                    let mut resolved = ResolvedTag::SetBackgroundColor(concrete);
                    finish_remaining(stub, resolved.tag_mut(), &stream);
                    resolved
                }
                Err(_) => ResolvedTag::Error(stub.clone()),
            }
        }
        ProtectTag::ID => {
            let mut stream = payload_stream(stub);
            match ProtectTag::from_data(&mut stream, data) {
                Ok(concrete) => {
                    let mut resolved = ResolvedTag::Protect(concrete);
                    finish_remaining(stub, resolved.tag_mut(), &stream);
                    resolved
                }
                Err(_) => ResolvedTag::Error(stub.clone()),
            }
        }
        PathsArePostScriptTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved =
                ResolvedTag::PathsArePostScript(PathsArePostScriptTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        SyncFrameTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved = ResolvedTag::SyncFrame(SyncFrameTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        FreeAllTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved = ResolvedTag::FreeAll(FreeAllTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        _ => ResolvedTag::Unknown(UnknownTag::from_stub(stub)),
    }
}
