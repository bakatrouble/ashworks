// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `resolve_tag`: the arm-for-arm
//! `resolveTag` switch match (Java
//! `SWFInputStream.resolveTag`).

use super::csm_settings_tag::CsmSettingsTag;
use super::debug_id_tag::DebugIdTag;
use super::define_binary_data_tag::DefineBinaryDataTag;
use super::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use super::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use super::define_bits_jpeg4_tag::DefineBitsJpeg4Tag;
use super::define_bits_lossless_tag::DefineBitsLosslessTag;
use super::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use super::define_bits_tag::DefineBitsTag;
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
use super::do_init_action_tag::DoInitActionTag;
use super::enable_debugger_tag::EnableDebuggerTag;
use super::enable_telemetry_tag::EnableTelemetryTag;
use super::export_assets_tag::ExportAssetsTag;
use super::file_attributes_tag::FileAttributesTag;
use super::font_ref_tag::FontRefTag;
use super::gen_command_tag::GenCommandTag;
use super::import_assets_tag::ImportAssetsTag;
use super::import_assets2_tag::ImportAssets2Tag;
use super::metadata_tag::MetadataTag;
use super::place_image_private_tag::PlaceImagePrivateTag;
use super::resolve_tag_match_deferred::resolve_tag_match_deferred;
use super::resolved_tag::ResolvedTag;
use super::script_limits_tag::ScriptLimitsTag;
use super::set_tab_index_tag::SetTabIndexTag;
use super::sound_stream_block_tag::SoundStreamBlockTag;
use super::sound_stream_head_tag::SoundStreamHeadTag;
use super::sound_stream_head2_tag::SoundStreamHead2Tag;
use super::start_sound_tag::StartSoundTag;
use super::start_sound2_tag::StartSound2Tag;
use super::symbol_class_tag::SymbolClassTag;
use super::tag_stub::TagStub;
use super::tag_stub_resolution::{data_range, finish_remaining, payload_stream, resolve_with};
use super::unknown_tag::UnknownTag;
use super::video_frame_tag::VideoFrameTag;
use crate::flash::helpers::byte_array_range::ByteArrayRange;

/// Arm-for-arm `resolveTag` switch (Java
/// `SWFInputStream.resolveTag`).
fn resolve_tag_group_b(stub: &TagStub, data: ByteArrayRange) -> Option<ResolvedTag> {
    match stub.tag.id {
        GenCommandTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(GenCommandTag::from_data(sis, data)?),
            ResolvedTag::GenCommand,
        )),
        FontRefTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(FontRefTag::from_data(sis, data)?),
            ResolvedTag::FontRef,
        )),
        EnableDebuggerTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(EnableDebuggerTag::from_data(sis, data)?),
            ResolvedTag::EnableDebugger,
        )),
        ScriptLimitsTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(ScriptLimitsTag::from_data(sis, data)?),
            ResolvedTag::ScriptLimits,
        )),
        FileAttributesTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(FileAttributesTag::from_data(sis, data)?),
            ResolvedTag::FileAttributes,
        )),
        DoAbcTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DoAbcTag::from_data(sis, data)?),
            ResolvedTag::DoAbc,
        )),
        DefineScalingGridTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineScalingGridTag::from_data(sis, data)?),
            ResolvedTag::DefineScalingGrid,
        )),
        DoAbc2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DoAbc2Tag::from_data(sis, data)?),
            ResolvedTag::DoAbc2,
        )),
        DefineBinaryDataTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBinaryDataTag::from_data(sis, data)?),
            ResolvedTag::DefineBinaryData,
        )),
        DefineVideoTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineVideoTag::from_data(sis, data)?),
            ResolvedTag::DefineVideo,
        )),
        ExportAssetsTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(ExportAssetsTag::from_data(sis, data)?),
            ResolvedTag::ExportAssets,
        )),
        ImportAssetsTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(ImportAssetsTag::from_data(sis, data)?),
            ResolvedTag::ImportAssets,
        )),
        VideoFrameTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(VideoFrameTag::from_data(sis, data)?),
            ResolvedTag::VideoFrame,
        )),
        _ => None,
    }
}

fn resolve_tag_group_c(stub: &TagStub, data: ByteArrayRange) -> Option<ResolvedTag> {
    match stub.tag.id {
        DebugIdTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DebugIdTag::from_data(sis, data)?),
            ResolvedTag::DebugId,
        )),
        SetTabIndexTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(SetTabIndexTag::from_data(sis, data)?),
            ResolvedTag::SetTabIndex,
        )),
        ImportAssets2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(ImportAssets2Tag::from_data(sis, data)?),
            ResolvedTag::ImportAssets2,
        )),
        SymbolClassTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(SymbolClassTag::from_data(sis, data)?),
            ResolvedTag::SymbolClass,
        )),
        MetadataTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved = ResolvedTag::Metadata(MetadataTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            Some(resolved)
        }
        DefineSceneAndFrameLabelDataTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineSceneAndFrameLabelDataTag::from_data(sis, data)?),
            ResolvedTag::DefineSceneAndFrameLabelData,
        )),
        DefineFontNameTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontNameTag::from_data(sis, data)?),
            ResolvedTag::DefineFontName,
        )),
        EnableTelemetryTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(EnableTelemetryTag::from_data(sis, data)?),
            ResolvedTag::EnableTelemetry,
        )),
        StartSoundTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(StartSoundTag::from_data(sis, data)?),
            ResolvedTag::StartSound,
        )),
        SoundStreamHeadTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(SoundStreamHeadTag::from_data(sis, data)?),
            ResolvedTag::SoundStreamHead,
        )),
        SoundStreamBlockTag::ID => {
            let mut stream = payload_stream(stub);
            let mut resolved =
                ResolvedTag::SoundStreamBlock(SoundStreamBlockTag::from_data(&mut stream, data));
            finish_remaining(stub, resolved.tag_mut(), &stream);
            Some(resolved)
        }
        SoundStreamHead2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(SoundStreamHead2Tag::from_data(sis, data)?),
            ResolvedTag::SoundStreamHead2,
        )),
        DoInitActionTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DoInitActionTag::from_data(sis, data)?),
            ResolvedTag::DoInitAction,
        )),
        _ => None,
    }
}

fn resolve_tag_group_d(stub: &TagStub, data: ByteArrayRange) -> Option<ResolvedTag> {
    match stub.tag.id {
        DefineVideoStreamTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineVideoStreamTag::from_data(sis, data)?),
            ResolvedTag::DefineVideoStream,
        )),
        DefineFontInfo2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontInfo2Tag::from_data(sis, data)?),
            ResolvedTag::DefineFontInfo2,
        )),
        DefineFontAlignZonesTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineFontAlignZonesTag::from_data(sis, data)?),
            ResolvedTag::DefineFontAlignZones,
        )),
        CsmSettingsTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(CsmSettingsTag::from_data(sis, data)?),
            ResolvedTag::CsmSettings,
        )),
        StartSound2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(StartSound2Tag::from_data(sis, data)?),
            ResolvedTag::StartSound2,
        )),
        DefineBitsTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsTag::from_data(sis, data)?),
            ResolvedTag::DefineBits,
        )),
        DefineSoundTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineSoundTag::from_data(sis, data)?),
            ResolvedTag::DefineSound,
        )),
        DefineBitsLosslessTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsLosslessTag::from_data(sis, data)?),
            ResolvedTag::DefineBitsLossless,
        )),
        DefineBitsJpeg2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg2Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg2,
        )),
        DefineBitsJpeg3Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg3Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg3,
        )),
        DefineBitsLossless2Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsLossless2Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsLossless2,
        )),
        PlaceImagePrivateTag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(PlaceImagePrivateTag::from_data(sis, data)?),
            ResolvedTag::PlaceImagePrivate,
        )),
        DefineBitsJpeg4Tag::ID => Some(resolve_with(
            stub,
            data,
            |sis, data| Ok(DefineBitsJpeg4Tag::from_data(sis, data)?),
            ResolvedTag::DefineBitsJpeg4,
        )),
        _ => None,
    }
}

pub(crate) fn resolve_tag_match(stub: &TagStub) -> ResolvedTag {
    let data = data_range(stub);
    if let Some(resolved) = resolve_tag_match_deferred(stub) {
        return resolved;
    }
    if let Some(resolved) = super::resolve_tag_group_a::resolve_tag_group_a(stub, data.clone()) {
        return resolved;
    }
    if let Some(resolved) = resolve_tag_group_b(stub, data.clone()) {
        return resolved;
    }
    if let Some(resolved) = resolve_tag_group_c(stub, data.clone()) {
        return resolved;
    }
    if let Some(resolved) = resolve_tag_group_d(stub, data) {
        return resolved;
    }
    ResolvedTag::Unknown(UnknownTag::from_stub(stub))
}
