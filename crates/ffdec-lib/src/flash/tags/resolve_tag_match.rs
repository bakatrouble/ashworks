// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `resolve_tag`: the arm-for-arm
//! `resolveTag` switch match (Java
//! `SWFInputStream.resolveTag`).

use super::character_set_tag::CharacterSetTag;
use super::csm_settings_tag::CsmSettingsTag;
use super::debug_id_tag::DebugIdTag;
use super::define_binary_data_tag::DefineBinaryDataTag;
use super::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use super::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use super::define_bits_jpeg4_tag::DefineBitsJpeg4Tag;
use super::define_bits_lossless_tag::DefineBitsLosslessTag;
use super::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use super::define_bits_tag::DefineBitsTag;
use super::define_button_cxform_tag::DefineButtonCxformTag;
use super::define_button_sound_tag::DefineButtonSoundTag;
use super::define_font_align_zones_tag::DefineFontAlignZonesTag;
use super::define_font_info2_tag::DefineFontInfo2Tag;
use super::define_font_name_tag::DefineFontNameTag;
use super::define_scaling_grid_tag::DefineScalingGridTag;
use super::define_scene_and_frame_label_data_tag::DefineSceneAndFrameLabelDataTag;
use super::define_sound_tag::DefineSoundTag;
use super::define_video_stream_tag::DefineVideoStreamTag;
use super::define_video_tag::DefineVideoTag;
use super::do_abc_tag::DoAbcTag;
use super::do_abc2_tag::DoAbc2Tag;
use super::do_action_tag::DoActionTag;
use super::do_init_action_tag::DoInitActionTag;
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
use super::place_image_private_tag::PlaceImagePrivateTag;
use super::protect_tag::ProtectTag;
use super::remove_object_tag::RemoveObjectTag;
use super::remove_object2_tag::RemoveObject2Tag;
use super::resolve_helpers::{
    data_range, finish_remaining, payload_stream, resolve_empty, resolve_with,
};
use super::resolved_tag::ResolvedTag;
use super::script_limits_tag::ScriptLimitsTag;
use super::set_background_color_tag::SetBackgroundColorTag;
use super::set_tab_index_tag::SetTabIndexTag;
use super::show_frame_tag::ShowFrameTag;
use super::sound_stream_block_tag::SoundStreamBlockTag;
use super::sound_stream_head_tag::SoundStreamHeadTag;
use super::sound_stream_head2_tag::SoundStreamHead2Tag;
use super::start_sound_tag::StartSoundTag;
use super::start_sound2_tag::StartSound2Tag;
use super::symbol_class_tag::SymbolClassTag;
use super::sync_frame_tag::SyncFrameTag;
use super::tag_stub::TagStub;
use super::unknown_tag::UnknownTag;
use super::video_frame_tag::VideoFrameTag;

/// Arm-for-arm `resolveTag` switch (Java
/// `SWFInputStream.resolveTag`).
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the upstream resolveTag switch arm-for-arm"
)]
pub(crate) fn resolve_tag_match(stub: &TagStub) -> ResolvedTag {
    let data = data_range(stub);
    match stub.tag.id {
        EndTag::ID => resolve_empty(stub, data, |data| ResolvedTag::End(EndTag::from_data(data))),
        ShowFrameTag::ID => resolve_empty(stub, data, |data| {
            ResolvedTag::ShowFrame(ShowFrameTag::from_data(data))
        }),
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
        PathsArePostScriptTag::ID => resolve_empty(stub, data, |data| {
            ResolvedTag::PathsArePostScript(PathsArePostScriptTag::from_data(data))
        }),
        RemoveObject2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(RemoveObject2Tag::from_data(sis, data)?),
            ResolvedTag::RemoveObject2,
        ),
        SyncFrameTag::ID => resolve_empty(stub, data, |data| {
            ResolvedTag::SyncFrame(SyncFrameTag::from_data(data))
        }),
        FreeAllTag::ID => resolve_empty(stub, data, |data| {
            ResolvedTag::FreeAll(FreeAllTag::from_data(data))
        }),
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
        StartSoundTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(StartSoundTag::from_data(sis, data)?),
            ResolvedTag::StartSound,
        ),
        SoundStreamHeadTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(SoundStreamHeadTag::from_data(sis, data)?),
            ResolvedTag::SoundStreamHead,
        ),
        SoundStreamBlockTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved =
                ResolvedTag::SoundStreamBlock(SoundStreamBlockTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            resolved
        }
        SoundStreamHead2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(SoundStreamHead2Tag::from_data(sis, data)?),
            ResolvedTag::SoundStreamHead2,
        ),
        DoInitActionTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DoInitActionTag::from_data(sis, data)?),
            ResolvedTag::DoInitAction,
        ),
        DefineVideoStreamTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineVideoStreamTag::from_data(sis, data)?),
            ResolvedTag::DefineVideoStream,
        ),
        DefineFontInfo2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontInfo2Tag::from_data(sis, data)?),
            ResolvedTag::DefineFontInfo2,
        ),
        DefineFontAlignZonesTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontAlignZonesTag::from_data(sis, data)?),
            ResolvedTag::DefineFontAlignZones,
        ),
        CsmSettingsTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(CsmSettingsTag::from_data(sis, data)?),
            ResolvedTag::CsmSettings,
        ),
        StartSound2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(StartSound2Tag::from_data(sis, data)?),
            ResolvedTag::StartSound2,
        ),
        DefineBitsTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsTag::from_data(sis, data)?),
            ResolvedTag::DefineBits,
        ),
        DefineSoundTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineSoundTag::from_data(sis, data)?),
            ResolvedTag::DefineSound,
        ),
        DefineBitsLosslessTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsLosslessTag::from_data(sis, data)?),
            ResolvedTag::DefineBitsLossless,
        ),
        DefineBitsJpeg2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg2Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg2,
        ),
        DefineBitsJpeg3Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg3Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg3,
        ),
        DefineBitsLossless2Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsLossless2Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsLossless2,
        ),
        PlaceImagePrivateTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceImagePrivateTag::from_data(sis, data)?),
            ResolvedTag::PlaceImagePrivate,
        ),
        DefineBitsJpeg4Tag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg4Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg4,
        ),
        DoActionTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DoActionTag::from_data(sis, data)?),
            ResolvedTag::DoAction,
        ),
        DefineButtonSoundTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButtonSoundTag::from_data(sis, data)?),
            ResolvedTag::DefineButtonSound,
        ),
        DefineButtonCxformTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineButtonCxformTag::from_data(sis, data)?),
            ResolvedTag::DefineButtonCxform,
        ),
        CharacterSetTag::ID => resolve_with(
            stub,
            data,
            |sis, data| Ok(CharacterSetTag::from_data(sis, data)?),
            ResolvedTag::CharacterSet,
        ),
        _ => ResolvedTag::Unknown(UnknownTag::from_stub(stub)),
    }
}
