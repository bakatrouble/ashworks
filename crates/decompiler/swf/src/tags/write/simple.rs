// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers for the simple tag family
//! (Java `getData` per tag file; line citations
//! in each function). Empty-payload tags write
//! nothing, like upstream's empty `getData`.

use crate::numconv::wrap_u8_u32;
use crate::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::tags::character_set_tag::CharacterSetTag;
use crate::tags::debug_id_tag::DebugIdTag;
use crate::tags::define_video_tag::DefineVideoTag;
use crate::tags::enable_debugger_tag::EnableDebuggerTag;
use crate::tags::enable_debugger2_tag::EnableDebugger2Tag;
use crate::tags::enable_telemetry_tag::EnableTelemetryTag;
use crate::tags::end_tag::EndTag;
use crate::tags::file_attributes_tag::FileAttributesTag;
use crate::tags::font_ref_tag::FontRefTag;
use crate::tags::frame_label_tag::FrameLabelTag;
use crate::tags::free_all_tag::FreeAllTag;
use crate::tags::free_character_tag::FreeCharacterTag;
use crate::tags::gen_command_tag::GenCommandTag;
use crate::tags::jpeg_tables_tag::JpegTablesTag;
use crate::tags::metadata_tag::MetadataTag;
use crate::tags::name_character_tag::NameCharacterTag;
use crate::tags::paths_are_post_script_tag::PathsArePostScriptTag;
use crate::tags::product_info_tag::ProductInfoTag;
use crate::tags::protect_tag::ProtectTag;
use crate::tags::remove_object_tag::RemoveObjectTag;
use crate::tags::remove_object2_tag::RemoveObject2Tag;
use crate::tags::script_limits_tag::ScriptLimitsTag;
use crate::tags::serial_number_tag::SerialNumberTag;
use crate::tags::set_background_color_tag::SetBackgroundColorTag;
use crate::tags::set_tab_index_tag::SetTabIndexTag;
use crate::tags::show_frame_tag::ShowFrameTag;
use crate::tags::sync_frame_tag::SyncFrameTag;
use crate::tags::tag_stub::TagStub;
use crate::tags::unknown_tag::UnknownTag;
use crate::tags::video_frame_tag::VideoFrameTag;

/// EndTag.getData (EndTag.java:69, empty).
pub fn write_end(_tag: &EndTag, _sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    Ok(())
}

/// ShowFrameTag.getData (ShowFrameTag.java:93, empty).
pub fn write_show_frame(_tag: &ShowFrameTag, _sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    Ok(())
}

/// PathsArePostScriptTag.getData (:63, empty).
pub fn write_paths_are_post_script(
    _tag: &PathsArePostScriptTag,
    _sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    Ok(())
}

/// SyncFrameTag.getData (:63, empty).
pub fn write_sync_frame(_tag: &SyncFrameTag, _sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    Ok(())
}

/// FreeAllTag.getData (:63, empty).
pub fn write_free_all(_tag: &FreeAllTag, _sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    Ok(())
}

/// FreeCharacterTag.getData (:75).
pub fn write_free_character(
    tag: &FreeCharacterTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)
}

/// RemoveObjectTag.getData (:89).
pub fn write_remove_object(
    tag: &RemoveObjectTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.depth)
}

/// RemoveObject2Tag.getData (:78).
pub fn write_remove_object2(
    tag: &RemoveObject2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.depth)
}

/// JPEGTablesTag.getData (:68).
pub fn write_jpeg_tables(tag: &JpegTablesTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_range(&tag.jpeg_data);
    Ok(())
}

/// SetBackgroundColorTag.getData (:73).
pub fn write_set_background_color(
    tag: &SetBackgroundColorTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_rgb(&tag.background_color)
}

/// ProtectTag.getData (:97).
pub fn write_protect(tag: &ProtectTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.reserved)?;
    if !tag.password_hash.is_empty() {
        sos.write_string(&tag.password_hash)?;
    }
    Ok(())
}

/// NameCharacterTag.getData (:98).
pub fn write_name_character(
    tag: &NameCharacterTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_string(&tag.name)?;
    if tag.character_type != NameCharacterTag::TYPE_NOT_SET {
        sos.write_ui16(tag.character_type)?;
    }
    Ok(())
}

/// FrameLabelTag.getData (:78).
pub fn write_frame_label(tag: &FrameLabelTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_string(&tag.name)?;
    if tag.named_anchor {
        sos.write_ui8(1)?;
    }
    Ok(())
}

/// GenCommandTag.getData (:179).
pub fn write_gen_command(tag: &GenCommandTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    let mut cmd_type = 0;
    if tag.type_movie {
        cmd_type |= GenCommandTag::TYPE_MOVIE;
    }
    if tag.type_button {
        cmd_type |= GenCommandTag::TYPE_BUTTON;
    }
    if tag.type_graphics {
        cmd_type |= GenCommandTag::TYPE_GRAPHICS;
    }
    if tag.type_global {
        cmd_type |= GenCommandTag::TYPE_GLOBAL;
    }
    sos.write_ui16(cmd_type)?;
    sos.write_ui16(tag.depth)?;
    if tag.type_graphics {
        let mut flags = 0;
        if tag.flag_loop {
            flags |= GenCommandTag::FLAG_LOOP;
        }
        if tag.flag_play_once {
            flags |= GenCommandTag::FLAG_PLAY_ONCE;
        }
        if tag.flag_single_frame {
            flags |= GenCommandTag::FLAG_SINGLE_FRAME;
        }
        sos.write_ui16(flags)?;
        sos.write_ui16(tag.frame_num)?;
    }
    sos.write_string(&tag.get_command_string())
}

/// FontRefTag.getData (:75).
pub fn write_font_ref(tag: &FontRefTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_string(&tag.font_file_name)
}

/// EnableDebuggerTag.getData (:99).
pub fn write_enable_debugger(
    tag: &EnableDebuggerTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_password_tag_like(tag.reserved, tag.password_hash.as_ref(), sos)
}

/// EnableDebugger2Tag.getData (:98).
pub fn write_enable_debugger2(
    tag: &EnableDebugger2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_password_tag_like(tag.reserved, tag.password_hash.as_ref(), sos)
}

fn write_password_tag_like(
    reserved: i32,
    password_hash: Option<&String>,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(reserved)?;
    if let Some(hash) = password_hash {
        sos.write_string(hash)?;
    }
    Ok(())
}

/// ScriptLimitsTag.getData (:73).
pub fn write_script_limits(
    tag: &ScriptLimitsTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.max_recursion_depth)?;
    sos.write_ui16(tag.script_timeout_seconds)
}

/// FileAttributesTag.getData (:114).
pub fn write_file_attributes(
    tag: &FileAttributesTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ub(1, i32::from(tag.reserved_a).into())?;
    sos.write_ub(1, i32::from(tag.use_direct_blit).into())?;
    sos.write_ub(1, i32::from(tag.use_gpu).into())?;
    sos.write_ub(1, i32::from(tag.has_metadata).into())?;
    sos.write_ub(1, i32::from(tag.action_script3).into())?;
    sos.write_ub(1, i32::from(tag.no_cross_domain_cache).into())?;
    sos.write_ub(1, i32::from(tag.swf_relative_urls).into())?;
    sos.write_ub(1, i32::from(tag.use_network).into())?;
    sos.write_ub(1, i32::from(tag.broker_product_manager).into())?;
    sos.write_ub(1, i32::from(tag.broker_local_connection).into())?;
    sos.write_ub(22, i64::from(tag.reserved_c))
}

/// DefineVideoTag.getData (:75).
pub fn write_define_video(tag: &DefineVideoTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.video_id)?;
    sos.write_string(&tag.video_file_name)
}

/// VideoFrameTag.getData (:86).
pub fn write_video_frame(tag: &VideoFrameTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.stream_id)?;
    sos.write_ui16(tag.frame_num)?;
    sos.write_range(&tag.video_data);
    Ok(())
}

/// DebugIDTag.getData (:81; the length warning is
/// a log line upstream and is dropped).
pub fn write_debug_id(tag: &DebugIdTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_bytes(&tag.debug_id);
    Ok(())
}

/// SetTabIndexTag.getData (:87).
pub fn write_set_tab_index(tag: &SetTabIndexTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.depth)?;
    sos.write_ui16(tag.tab_index)
}

/// MetadataTag.getData (:73).
pub fn write_metadata(tag: &MetadataTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_string(&tag.xml_metadata)
}

/// EnableTelemetryTag.getData (:100).
pub fn write_enable_telemetry(
    tag: &EnableTelemetryTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ub(16, i64::from(tag.reserved))?;
    if let Some(hash) = &tag.password_hash {
        sos.write_bytes(&hex_to_bytes(hash));
    }
    Ok(())
}

/// ProductInfoTag.getData (:113).
pub fn write_product_info(tag: &ProductInfoTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui32(tag.product_id)?;
    sos.write_ui32(tag.edition)?;
    sos.write_ui8(tag.major_version)?;
    sos.write_ui8(tag.minor_version)?;
    sos.write_ui32(tag.build_low)?;
    sos.write_ui32(tag.build_high)?;
    sos.write_ui32(tag.compilation_date_low)?;
    sos.write_ui32(tag.compilation_date_high)
}

/// SerialNumberTag.getData (:66).
pub fn write_serial_number(
    tag: &SerialNumberTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_string(&tag.serial_number)
}

/// CharacterSetTag.getData (:68).
pub fn write_character_set(
    tag: &CharacterSetTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.shift_jis)?;
    sos.write_ui16(tag.mac_roman)
}

/// Hex decode (Java `Helper.hexToByteArray`):
/// pairs of hex digits; malformed input yields
/// the bytes decoded so far (upstream throws;
/// parsed hashes are always well-formed).
pub(crate) fn hex_to_bytes(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut ret = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index + 1 < bytes.len() {
        let hi = (bytes[index] as char).to_digit(16);
        let lo = (bytes[index + 1] as char).to_digit(16);
        match (hi, lo) {
            (Some(hi), Some(lo)) => {
                ret.push(wrap_u8_u32((hi << 4) | lo));
            }
            _ => break,
        }
        index += 2;
    }
    ret
}

/// TagStub.getData (TagStub.java:63).
pub fn write_error_stub(stub: &TagStub, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    if let Some(original) = stub.tag.get_original_data() {
        sos.write_bytes(&original);
    }
    Ok(())
}

/// UnknownTag.getData (UnknownTag.java:58).
pub fn write_unknown(tag: &UnknownTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    if let Some(data) = &tag.unknown_data {
        sos.write_range(data);
    }
    Ok(())
}
