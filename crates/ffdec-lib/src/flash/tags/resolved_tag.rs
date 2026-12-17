// SPDX-License-Identifier: LGPL-3.0-or-later
//! Resolved tag representation (layout split of
//! `resolve_tag`): the `ResolvedTag` enum over the
//! ported concrete tag classes.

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
use super::define_button_tag::DefineButtonTag;
use super::define_button2_tag::DefineButton2Tag;
use super::define_font_align_zones_tag::DefineFontAlignZonesTag;
use super::define_font_info_tag::DefineFontInfoTag;
use super::define_font_info2_tag::DefineFontInfo2Tag;
use super::define_font_name_tag::DefineFontNameTag;
use super::define_morph_shape_tag::DefineMorphShapeTag;
use super::define_morph_shape2_tag::DefineMorphShape2Tag;
use super::define_scaling_grid_tag::DefineScalingGridTag;
use super::define_scene_and_frame_label_data_tag::DefineSceneAndFrameLabelDataTag;
use super::define_shape_tag::DefineShapeTag;
use super::define_shape2_tag::DefineShape2Tag;
use super::define_shape3_tag::DefineShape3Tag;
use super::define_shape4_tag::DefineShape4Tag;
use super::define_sound_tag::DefineSoundTag;
use super::define_text_format_tag::DefineTextFormatTag;
use super::define_video_stream_tag::DefineVideoStreamTag;
use super::define_video_tag::DefineVideoTag;
use super::do_abc_tag::DoAbcTag;
use super::do_abc2_tag::DoAbc2Tag;
use super::do_action_tag::DoActionTag;
use super::do_init_action_tag::DoInitActionTag;
use super::enable_debugger_tag::EnableDebuggerTag;
use super::enable_debugger2_tag::EnableDebugger2Tag;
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
use super::place_object_tag::PlaceObjectTag;
use super::place_object2_tag::PlaceObject2Tag;
use super::place_object3_tag::PlaceObject3Tag;
use super::place_object4_tag::PlaceObject4Tag;
use super::product_info_tag::ProductInfoTag;
use super::protect_tag::ProtectTag;
use super::remove_object_tag::RemoveObjectTag;
use super::remove_object2_tag::RemoveObject2Tag;
use super::script_limits_tag::ScriptLimitsTag;
use super::serial_number_tag::SerialNumberTag;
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
use super::tag::Tag;
use super::tag_stub::TagStub;
use super::unknown_tag::UnknownTag;
use super::video_frame_tag::VideoFrameTag;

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
    /// RemoveObject2 tag (id 28).
    RemoveObject2(RemoveObject2Tag),
    /// SyncFrame tag (id 29).
    SyncFrame(SyncFrameTag),
    /// FreeAll tag (id 31).
    FreeAll(FreeAllTag),
    /// NameCharacter tag (id 40).
    NameCharacter(NameCharacterTag),
    /// FrameLabel tag (id 43).
    FrameLabel(FrameLabelTag),
    /// GenCommand tag (id 49).
    GenCommand(GenCommandTag),
    /// FontRef tag (id 52).
    FontRef(FontRefTag),
    /// EnableDebugger tag (id 58).
    EnableDebugger(EnableDebuggerTag),
    /// ScriptLimits tag (id 65).
    ScriptLimits(ScriptLimitsTag),
    /// FileAttributes tag (id 69).
    FileAttributes(FileAttributesTag),
    /// DoABC tag (id 72).
    DoAbc(DoAbcTag),
    /// DefineScalingGrid tag (id 78).
    DefineScalingGrid(DefineScalingGridTag),
    /// DoABC2 tag (id 82).
    DoAbc2(DoAbc2Tag),
    /// DefineBinaryData tag (id 87).
    DefineBinaryData(DefineBinaryDataTag),
    /// DefineVideo tag (id 38).
    DefineVideo(DefineVideoTag),
    /// ExportAssets tag (id 56).
    ExportAssets(ExportAssetsTag),
    /// ImportAssets tag (id 57).
    ImportAssets(ImportAssetsTag),
    /// VideoFrame tag (id 61).
    VideoFrame(VideoFrameTag),
    /// DebugID tag (id 63).
    DebugId(DebugIdTag),
    /// SetTabIndex tag (id 66).
    SetTabIndex(SetTabIndexTag),
    /// ImportAssets2 tag (id 71).
    ImportAssets2(ImportAssets2Tag),
    /// SymbolClass tag (id 76).
    SymbolClass(SymbolClassTag),
    /// Metadata tag (id 77).
    Metadata(MetadataTag),
    /// DefineSceneAndFrameLabelData tag (id 86).
    DefineSceneAndFrameLabelData(DefineSceneAndFrameLabelDataTag),
    /// DefineFontName tag (id 88).
    DefineFontName(DefineFontNameTag),
    /// EnableTelemetry tag (id 93).
    EnableTelemetry(EnableTelemetryTag),
    /// StartSound tag (id 15).
    StartSound(StartSoundTag),
    /// SoundStreamHead tag (id 18).
    SoundStreamHead(SoundStreamHeadTag),
    /// SoundStreamBlock tag (id 19).
    SoundStreamBlock(SoundStreamBlockTag),
    /// SoundStreamHead2 tag (id 45).
    SoundStreamHead2(SoundStreamHead2Tag),
    /// DoInitAction tag (id 59).
    DoInitAction(DoInitActionTag),
    /// DefineVideoStream tag (id 60).
    DefineVideoStream(DefineVideoStreamTag),
    /// DefineFontInfo2 tag (id 62).
    DefineFontInfo2(DefineFontInfo2Tag),
    /// DefineFontAlignZones tag (id 73).
    DefineFontAlignZones(DefineFontAlignZonesTag),
    /// CSMSettings tag (id 74).
    CsmSettings(CsmSettingsTag),
    /// StartSound2 tag (id 89).
    StartSound2(StartSound2Tag),
    /// DefineBits tag (id 6).
    DefineBits(DefineBitsTag),
    /// DefineSound tag (id 14).
    DefineSound(DefineSoundTag),
    /// DefineBitsLossless tag (id 20).
    DefineBitsLossless(DefineBitsLosslessTag),
    /// DefineBitsJPEG2 tag (id 21).
    DefineBitsJpeg2(DefineBitsJpeg2Tag),
    /// DefineBitsJPEG3 tag (id 35).
    DefineBitsJpeg3(DefineBitsJpeg3Tag),
    /// DefineBitsLossless2 tag (id 36).
    DefineBitsLossless2(DefineBitsLossless2Tag),
    /// PlaceImagePrivate tag (id 85).
    PlaceImagePrivate(PlaceImagePrivateTag),
    /// DefineBitsJPEG4 tag (id 90).
    DefineBitsJpeg4(DefineBitsJpeg4Tag),
    /// DoAction tag (id 12).
    DoAction(DoActionTag),
    /// DefineButtonSound tag (id 17).
    DefineButtonSound(DefineButtonSoundTag),
    /// DefineButtonCxform tag (id 23).
    DefineButtonCxform(DefineButtonCxformTag),
    /// ProductInfo tag (id 41, SWF v7+).
    ProductInfo(ProductInfoTag),
    /// SerialNumber tag (id 41, SWF <7).
    SerialNumber(SerialNumberTag),
    /// CharacterSet tag (id 51).
    CharacterSet(CharacterSetTag),
    /// PlaceObject tag (id 4).
    PlaceObject(PlaceObjectTag),
    /// EnableDebugger2 tag (id 64).
    EnableDebugger2(EnableDebugger2Tag),
    /// PlaceObject2 tag (id 26).
    PlaceObject2(PlaceObject2Tag),
    /// DefineTextFormat tag (id 42).
    DefineTextFormat(DefineTextFormatTag),
    /// DefineFontInfo tag (id 13).
    DefineFontInfo(DefineFontInfoTag),
    /// PlaceObject3 tag (id 70).
    PlaceObject3(PlaceObject3Tag),
    PlaceObject4(PlaceObject4Tag),
    /// DefineButton tag (id 7).
    DefineButton(DefineButtonTag),
    /// DefineButton2 tag (id 34).
    DefineButton2(DefineButton2Tag),
    /// DefineShape tag (id 2).
    DefineShape(DefineShapeTag),
    /// DefineShape2 tag (id 22).
    DefineShape2(DefineShape2Tag),
    /// DefineShape3 tag (id 32).
    DefineShape3(DefineShape3Tag),
    DefineShape4(DefineShape4Tag),
    DefineMorphShape(DefineMorphShapeTag),
    DefineMorphShape2(DefineMorphShape2Tag),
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
            Self::RemoveObject2(tag) => &tag.tag,
            Self::SyncFrame(tag) => &tag.tag,
            Self::FreeAll(tag) => &tag.tag,
            Self::NameCharacter(tag) => &tag.tag,
            Self::FrameLabel(tag) => &tag.tag,
            Self::GenCommand(tag) => &tag.tag,
            Self::FontRef(tag) => &tag.tag,
            Self::EnableDebugger(tag) => &tag.tag,
            Self::ScriptLimits(tag) => &tag.tag,
            Self::FileAttributes(tag) => &tag.tag,
            Self::DoAbc(tag) => &tag.tag,
            Self::DefineScalingGrid(tag) => &tag.tag,
            Self::DoAbc2(tag) => &tag.tag,
            Self::DefineBinaryData(tag) => &tag.tag,
            Self::DefineVideo(tag) => &tag.tag,
            Self::ExportAssets(tag) => &tag.tag,
            Self::ImportAssets(tag) => &tag.tag,
            Self::VideoFrame(tag) => &tag.tag,
            Self::DebugId(tag) => &tag.tag,
            Self::SetTabIndex(tag) => &tag.tag,
            Self::ImportAssets2(tag) => &tag.tag,
            Self::SymbolClass(tag) => &tag.tag,
            Self::Metadata(tag) => &tag.tag,
            Self::DefineSceneAndFrameLabelData(tag) => &tag.tag,
            Self::DefineFontName(tag) => &tag.tag,
            Self::EnableTelemetry(tag) => &tag.tag,
            Self::StartSound(tag) => &tag.tag,
            Self::SoundStreamHead(tag) => &tag.tag,
            Self::SoundStreamBlock(tag) => &tag.tag,
            Self::SoundStreamHead2(tag) => &tag.tag,
            Self::DoInitAction(tag) => &tag.tag,
            Self::DefineVideoStream(tag) => &tag.tag,
            Self::DefineFontInfo2(tag) => &tag.tag,
            Self::DefineFontAlignZones(tag) => &tag.tag,
            Self::CsmSettings(tag) => &tag.tag,
            Self::StartSound2(tag) => &tag.tag,
            Self::DefineBits(tag) => &tag.tag,
            Self::DefineSound(tag) => &tag.tag,
            Self::DefineBitsLossless(tag) => &tag.tag,
            Self::DefineBitsJpeg2(tag) => &tag.tag,
            Self::DefineBitsJpeg3(tag) => &tag.tag,
            Self::DefineBitsLossless2(tag) => &tag.tag,
            Self::PlaceImagePrivate(tag) => &tag.tag,
            Self::DefineBitsJpeg4(tag) => &tag.tag,
            Self::DoAction(tag) => &tag.tag,
            Self::DefineButtonSound(tag) => &tag.tag,
            Self::DefineButtonCxform(tag) => &tag.tag,
            Self::ProductInfo(tag) => &tag.tag,
            Self::SerialNumber(tag) => &tag.tag,
            Self::CharacterSet(tag) => &tag.tag,
            Self::PlaceObject(tag) => &tag.tag,
            Self::EnableDebugger2(tag) => &tag.tag,
            Self::PlaceObject2(tag) => &tag.tag,
            Self::DefineTextFormat(tag) => &tag.tag,
            Self::DefineFontInfo(tag) => &tag.tag,
            Self::PlaceObject3(tag) => &tag.tag,
            Self::PlaceObject4(tag) => &tag.tag,
            Self::DefineButton(tag) => &tag.tag,
            Self::DefineButton2(tag) => &tag.tag,
            Self::DefineShape(tag) => &tag.tag,
            Self::DefineShape2(tag) => &tag.tag,
            Self::DefineShape3(tag) => &tag.tag,
            Self::DefineShape4(tag) => &tag.tag,
            Self::DefineMorphShape(tag) => &tag.tag,
            Self::DefineMorphShape2(tag) => &tag.tag,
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
            Self::RemoveObject2(tag) => &mut tag.tag,
            Self::SyncFrame(tag) => &mut tag.tag,
            Self::FreeAll(tag) => &mut tag.tag,
            Self::NameCharacter(tag) => &mut tag.tag,
            Self::FrameLabel(tag) => &mut tag.tag,
            Self::GenCommand(tag) => &mut tag.tag,
            Self::FontRef(tag) => &mut tag.tag,
            Self::EnableDebugger(tag) => &mut tag.tag,
            Self::ScriptLimits(tag) => &mut tag.tag,
            Self::FileAttributes(tag) => &mut tag.tag,
            Self::DoAbc(tag) => &mut tag.tag,
            Self::DefineScalingGrid(tag) => &mut tag.tag,
            Self::DoAbc2(tag) => &mut tag.tag,
            Self::DefineBinaryData(tag) => &mut tag.tag,
            Self::DefineVideo(tag) => &mut tag.tag,
            Self::ExportAssets(tag) => &mut tag.tag,
            Self::ImportAssets(tag) => &mut tag.tag,
            Self::VideoFrame(tag) => &mut tag.tag,
            Self::DebugId(tag) => &mut tag.tag,
            Self::SetTabIndex(tag) => &mut tag.tag,
            Self::ImportAssets2(tag) => &mut tag.tag,
            Self::SymbolClass(tag) => &mut tag.tag,
            Self::Metadata(tag) => &mut tag.tag,
            Self::DefineSceneAndFrameLabelData(tag) => &mut tag.tag,
            Self::DefineFontName(tag) => &mut tag.tag,
            Self::EnableTelemetry(tag) => &mut tag.tag,
            Self::StartSound(tag) => &mut tag.tag,
            Self::SoundStreamHead(tag) => &mut tag.tag,
            Self::SoundStreamBlock(tag) => &mut tag.tag,
            Self::SoundStreamHead2(tag) => &mut tag.tag,
            Self::DoInitAction(tag) => &mut tag.tag,
            Self::DefineVideoStream(tag) => &mut tag.tag,
            Self::DefineFontInfo2(tag) => &mut tag.tag,
            Self::DefineFontAlignZones(tag) => &mut tag.tag,
            Self::CsmSettings(tag) => &mut tag.tag,
            Self::StartSound2(tag) => &mut tag.tag,
            Self::DefineBits(tag) => &mut tag.tag,
            Self::DefineSound(tag) => &mut tag.tag,
            Self::DefineBitsLossless(tag) => &mut tag.tag,
            Self::DefineBitsJpeg2(tag) => &mut tag.tag,
            Self::DefineBitsJpeg3(tag) => &mut tag.tag,
            Self::DefineBitsLossless2(tag) => &mut tag.tag,
            Self::PlaceImagePrivate(tag) => &mut tag.tag,
            Self::DefineBitsJpeg4(tag) => &mut tag.tag,
            Self::DoAction(tag) => &mut tag.tag,
            Self::DefineButtonSound(tag) => &mut tag.tag,
            Self::DefineButtonCxform(tag) => &mut tag.tag,
            Self::ProductInfo(tag) => &mut tag.tag,
            Self::SerialNumber(tag) => &mut tag.tag,
            Self::CharacterSet(tag) => &mut tag.tag,
            Self::PlaceObject(tag) => &mut tag.tag,
            Self::EnableDebugger2(tag) => &mut tag.tag,
            Self::PlaceObject2(tag) => &mut tag.tag,
            Self::DefineTextFormat(tag) => &mut tag.tag,
            Self::DefineFontInfo(tag) => &mut tag.tag,
            Self::PlaceObject3(tag) => &mut tag.tag,
            Self::PlaceObject4(tag) => &mut tag.tag,
            Self::DefineButton(tag) => &mut tag.tag,
            Self::DefineButton2(tag) => &mut tag.tag,
            Self::DefineShape(tag) => &mut tag.tag,
            Self::DefineShape2(tag) => &mut tag.tag,
            Self::DefineShape3(tag) => &mut tag.tag,
            Self::DefineShape4(tag) => &mut tag.tag,
            Self::DefineMorphShape2(tag) => &mut tag.tag,
            Self::DefineMorphShape(tag) => &mut tag.tag,
            Self::Error(stub) => &mut stub.tag,
            Self::Unknown(tag) => &mut tag.tag,
        }
    }
}
