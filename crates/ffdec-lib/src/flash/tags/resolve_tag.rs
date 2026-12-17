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

use super::debug_id_tag::DebugIdTag;
use super::define_binary_data_tag::DefineBinaryDataTag;
use super::define_font_name_tag::DefineFontNameTag;
use super::define_scaling_grid_tag::DefineScalingGridTag;
use super::define_scene_and_frame_label_data_tag::DefineSceneAndFrameLabelDataTag;
use super::define_video_tag::DefineVideoTag;
use super::do_abc_tag::DoAbcTag;
use super::do_abc2_tag::DoAbc2Tag;
use super::enable_debugger_tag::EnableDebuggerTag;
use super::enable_telemetry_tag::EnableTelemetryTag;
use super::end_tag::EndTag;
use super::export_assets_tag::ExportAssetsTag;
use super::file_attributes_tag::FileAttributesTag;
use super::font_ref_tag::FontRefTag;
use super::frame_label_tag::FrameLabelTag;
use super::free_all_tag::FreeAllTag;
use super::free_character_tag::FreeCharacterTag;
use super::gen_command_tag::GenCommandTag;
use super::import_assets_tag::ImportAssetsTag;
use super::import_assets2_tag::ImportAssets2Tag;
use super::jpeg_tables_tag::JpegTablesTag;
use super::metadata_tag::MetadataTag;
use super::name_character_tag::NameCharacterTag;
use super::paths_are_post_script_tag::PathsArePostScriptTag;
use super::protect_tag::ProtectTag;
use super::remove_object_tag::RemoveObjectTag;
use super::remove_object2_tag::RemoveObject2Tag;
use super::script_limits_tag::ScriptLimitsTag;
use super::set_background_color_tag::SetBackgroundColorTag;
use super::set_tab_index_tag::SetTabIndexTag;
use super::show_frame_tag::ShowFrameTag;
use super::symbol_class_tag::SymbolClassTag;
use super::sync_frame_tag::SyncFrameTag;
use super::tag::Tag;
use super::tag_stub::TagStub;
use super::unknown_tag::UnknownTag;
use super::video_frame_tag::VideoFrameTag;

pub use super::resolved_tag::ResolvedTag;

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

/// Resolves one stub through a payload-reading
/// constructor (Java `new XTag(sis, data)` +
/// remainder capture; errors fall back to the
/// stub like Java's `readTagList` catch).
fn resolve_with<T>(
    stub: &TagStub,
    data: ByteArrayRange,
    build: impl FnOnce(&mut SwfInputStream<'_>, ByteArrayRange) -> Result<T, swf_error::AnyError>,
    wrap: impl FnOnce(T) -> ResolvedTag,
) -> ResolvedTag {
    let mut stream = payload_stream(stub);
    match build(&mut stream, data) {
        Ok(concrete) => {
            let mut resolved = wrap(concrete);
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        Err(_) => ResolvedTag::Error(stub.clone()),
    }
}

/// Error-erasure shim for `resolve_with` (both
/// port error types convert here).
mod swf_error {
    use crate::flash::end_of_stream_exception::EndOfStreamException;
    use crate::flash::swf_open_exception::SwfOpenException;

    /// Any constructor error (payload discarded:
    /// the resolver falls back to the stub like
    /// Java's catch, losing the detail).
    #[derive(Debug)]
    pub enum AnyError {
        /// End of stream.
        End,
        /// SWF open failure.
        Open,
    }

    impl From<EndOfStreamException> for AnyError {
        fn from(_error: EndOfStreamException) -> Self {
            Self::End
        }
    }

    impl From<SwfOpenException> for AnyError {
        fn from(_error: SwfOpenException) -> Self {
            Self::Open
        }
    }
}

/// Resolves one stub (Java `resolveTag` switch,
/// ported prefix).
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the upstream resolveTag switch arm-for-arm"
)]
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
        FreeCharacterTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(FreeCharacterTag::from_data(sis, data)?),
            ResolvedTag::FreeCharacter,
        ),
        RemoveObjectTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(RemoveObjectTag::from_data(sis, data)?),
            ResolvedTag::RemoveObject,
        ),
        JpegTablesTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved = ResolvedTag::JpegTables(JpegTablesTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        SetBackgroundColorTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(SetBackgroundColorTag::from_data(sis, data)?),
            ResolvedTag::SetBackgroundColor,
        ),
        ProtectTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(ProtectTag::from_data(sis, data)?),
            ResolvedTag::Protect,
        ),
        PathsArePostScriptTag::ID => {
            let stream = payload_stream(stub);
            let mut resolved =
                ResolvedTag::PathsArePostScript(PathsArePostScriptTag::from_data(data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        RemoveObject2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(RemoveObject2Tag::from_data(sis, data)?),
            ResolvedTag::RemoveObject2,
        ),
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
        NameCharacterTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(NameCharacterTag::from_data(sis, data)?),
            ResolvedTag::NameCharacter,
        ),
        FrameLabelTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(FrameLabelTag::from_data(sis, data)?),
            ResolvedTag::FrameLabel,
        ),
        GenCommandTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(GenCommandTag::from_data(sis, data)?),
            ResolvedTag::GenCommand,
        ),
        FontRefTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(FontRefTag::from_data(sis, data)?),
            ResolvedTag::FontRef,
        ),
        EnableDebuggerTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(EnableDebuggerTag::from_data(sis, data)?),
            ResolvedTag::EnableDebugger,
        ),
        ScriptLimitsTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(ScriptLimitsTag::from_data(sis, data)?),
            ResolvedTag::ScriptLimits,
        ),
        FileAttributesTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(FileAttributesTag::from_data(sis, data)?),
            ResolvedTag::FileAttributes,
        ),
        DoAbcTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DoAbcTag::from_data(sis, data)?),
            ResolvedTag::DoAbc,
        ),
        DefineScalingGridTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineScalingGridTag::from_data(sis, data)?),
            ResolvedTag::DefineScalingGrid,
        ),
        DoAbc2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DoAbc2Tag::from_data(sis, data)?),
            ResolvedTag::DoAbc2,
        ),
        DefineBinaryDataTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBinaryDataTag::from_data(sis, data)?),
            ResolvedTag::DefineBinaryData,
        ),
        DefineVideoTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineVideoTag::from_data(sis, data)?),
            ResolvedTag::DefineVideo,
        ),
        ExportAssetsTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(ExportAssetsTag::from_data(sis, data)?),
            ResolvedTag::ExportAssets,
        ),
        ImportAssetsTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(ImportAssetsTag::from_data(sis, data)?),
            ResolvedTag::ImportAssets,
        ),
        VideoFrameTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(VideoFrameTag::from_data(sis, data)?),
            ResolvedTag::VideoFrame,
        ),
        DebugIdTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DebugIdTag::from_data(sis, data)?),
            ResolvedTag::DebugId,
        ),
        SetTabIndexTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(SetTabIndexTag::from_data(sis, data)?),
            ResolvedTag::SetTabIndex,
        ),
        ImportAssets2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(ImportAssets2Tag::from_data(sis, data)?),
            ResolvedTag::ImportAssets2,
        ),
        SymbolClassTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(SymbolClassTag::from_data(sis, data)?),
            ResolvedTag::SymbolClass,
        ),
        MetadataTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved = ResolvedTag::Metadata(MetadataTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        DefineSceneAndFrameLabelDataTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineSceneAndFrameLabelDataTag::from_data(sis, data)?),
            ResolvedTag::DefineSceneAndFrameLabelData,
        ),
        DefineFontNameTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontNameTag::from_data(sis, data)?),
            ResolvedTag::DefineFontName,
        ),
        EnableTelemetryTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(EnableTelemetryTag::from_data(sis, data)?),
            ResolvedTag::EnableTelemetry,
        ),
        _ => ResolvedTag::Unknown(UnknownTag::from_stub(stub)),
    }
}
