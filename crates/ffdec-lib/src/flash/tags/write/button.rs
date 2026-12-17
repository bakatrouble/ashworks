// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: button family (Java
//! per-tag writers; citations inline).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_button_cxform_tag::DefineButtonCxformTag;
use crate::flash::tags::define_button_sound_tag::DefineButtonSoundTag;
use crate::flash::tags::define_button_tag::DefineButtonTag;
use crate::flash::tags::define_button2_tag::DefineButton2Tag;

/// DefineButtonTag.getData (:121). Java writes
/// `getActionBytes()` (serialized actions); the
/// port stores the raw action bytes from parse.
pub fn write_define_button(
    tag: &DefineButtonTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_button_record_list(&tag.characters, false)?;
    sos.write_range(&tag.action_bytes);
    Ok(())
}

/// DefineButtonTag.getDataNoScript (:128).
pub fn write_define_button_no_script(
    tag: &DefineButtonTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_button_record_list(&tag.characters, false)
}

/// DefineButton2Tag.getData (:126).
pub fn write_define_button2(
    tag: &DefineButton2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_ub(7, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.track_as_menu).into())?;
    let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
    scratch.write_button_record_list(&tag.characters, true)?;
    let br_data = scratch.finish();
    if tag.actions.is_empty() {
        sos.write_ui16(0)?;
    } else {
        sos.write_ui16(i32::try_from(br_data.len()).unwrap_or(i32::MAX) + 2)?;
    }
    sos.write_bytes(&br_data);
    sos.write_button_cond_action_list(&tag.actions)
}

/// DefineButton2Tag.getDataNoScript (:146).
pub fn write_define_button2_no_script(
    tag: &DefineButton2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_ub(7, i64::from(tag.reserved))?;
    sos.write_ub(1, i32::from(tag.track_as_menu).into())?;
    let mut scratch = SwfOutputStream::new(sos.get_version(), sos.get_charset());
    scratch.write_button_record_list(&tag.characters, true)?;
    let br_data = scratch.finish();
    sos.write_ui16(0)?;
    sos.write_bytes(&br_data);
    Ok(())
}

/// DefineButtonCxformTag.getData (:84).
pub fn write_define_button_cxform(
    tag: &DefineButtonCxformTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_cxform(&tag.button_color_transform)
}

/// DefineButtonSoundTag.getData (:116).
pub fn write_define_button_sound(
    tag: &DefineButtonSoundTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.button_id)?;
    sos.write_ui16(tag.button_sound_char0)?;
    if tag.button_sound_char0 != 0
        && let Some(info) = &tag.button_sound_info0
    {
        sos.write_sound_info(info)?;
    }
    sos.write_ui16(tag.button_sound_char1)?;
    if tag.button_sound_char1 != 0
        && let Some(info) = &tag.button_sound_info1
    {
        sos.write_sound_info(info)?;
    }
    sos.write_ui16(tag.button_sound_char2)?;
    if tag.button_sound_char2 != 0
        && let Some(info) = &tag.button_sound_info2
    {
        sos.write_sound_info(info)?;
    }
    sos.write_ui16(tag.button_sound_char3)?;
    if tag.button_sound_char3 != 0
        && let Some(info) = &tag.button_sound_info3
    {
        sos.write_sound_info(info)?;
    }
    Ok(())
}
