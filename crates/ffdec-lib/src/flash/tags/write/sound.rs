// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: sound family (Java
//! per-tag `getData`; citations inline).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_sound_tag::DefineSoundTag;
use crate::flash::tags::define_video_stream_tag::DefineVideoStreamTag;
use crate::flash::tags::sound_stream_block_tag::SoundStreamBlockTag;
use crate::flash::tags::sound_stream_head_tag::{SoundStreamHeadFields, SoundStreamHeadTag};
use crate::flash::tags::sound_stream_head2_tag::SoundStreamHead2Tag;
use crate::flash::tags::start_sound_tag::StartSoundTag;
use crate::flash::tags::start_sound2_tag::StartSound2Tag;
use crate::flash::types::sound::sound_format::format::MP3 as FORMAT_MP3;

fn write_sound_stream_head_fields(
    fields: &SoundStreamHeadFields,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    // SoundStreamHeadTag.getData (:140), shared by
    // SoundStreamHead2Tag.getData (:131).
    sos.write_ub(4, i64::from(fields.reserved))?;
    sos.write_ub(2, i64::from(fields.play_back_sound_rate))?;
    sos.write_ub(1, i32::from(fields.play_back_sound_size).into())?;
    sos.write_ub(1, i32::from(fields.play_back_sound_type).into())?;
    sos.write_ub(4, i64::from(fields.stream_sound_compression))?;
    sos.write_ub(2, i64::from(fields.stream_sound_rate))?;
    sos.write_ub(1, i32::from(fields.stream_sound_size).into())?;
    sos.write_ub(1, i32::from(fields.stream_sound_type).into())?;
    sos.write_ui16(fields.stream_sound_sample_count)?;
    if fields.stream_sound_compression == FORMAT_MP3 {
        sos.write_si16(fields.latency_seek)?;
    }
    Ok(())
}

/// SoundStreamHeadTag.getData (:140).
pub fn write_sound_stream_head(
    tag: &SoundStreamHeadTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_sound_stream_head_fields(&tag.fields, sos)
}

/// SoundStreamHead2Tag.getData (:131).
pub fn write_sound_stream_head2(
    tag: &SoundStreamHead2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_sound_stream_head_fields(&tag.fields, sos)
}

/// SoundStreamBlockTag.getData (:75).
pub fn write_sound_stream_block(
    tag: &SoundStreamBlockTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_range(&tag.stream_sound_data);
    Ok(())
}

/// StartSoundTag.getData (:85).
pub fn write_start_sound(tag: &StartSoundTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sound_id)?;
    sos.write_sound_info(&tag.sound_info)
}

/// StartSound2Tag.getData (:84).
pub fn write_start_sound2(tag: &StartSound2Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_string(&tag.sound_class_name)?;
    sos.write_sound_info(&tag.sound_info)
}

/// DefineSoundTag.getData (:120).
pub fn write_define_sound(tag: &DefineSoundTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sound_id)?;
    sos.write_ub(4, i64::from(tag.sound_format))?;
    sos.write_ub(2, i64::from(tag.sound_rate))?;
    sos.write_ub(1, i32::from(tag.sound_size).into())?;
    sos.write_ub(1, i32::from(tag.sound_type).into())?;
    sos.write_ui32(tag.sound_sample_count)?;
    sos.write_range(&tag.sound_data);
    Ok(())
}

/// DefineVideoStreamTag.getData (:242; bounds /
/// timeline fields are unported like the reader).
pub fn write_define_video_stream(
    tag: &DefineVideoStreamTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.num_frames)?;
    sos.write_ui16(tag.width)?;
    sos.write_ui16(tag.height)?;
    sos.write_ub(4, i64::from(tag.reserved))?;
    sos.write_ub(3, i64::from(tag.video_flags_deblocking))?;
    sos.write_ub(1, i32::from(tag.video_flags_smoothing).into())?;
    sos.write_ui8(tag.codec_id)
}
