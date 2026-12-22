// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: sprite/action/assets
//! family (Java per-tag writers; citations
//! inline). ABC/action payloads write the
//! parsed raw bytes (Java re-encodes the ABC
//! model / action list; raw storage is lossless
//! for parsed tags — documented deviation).
//! `getDataNoScript` filtering lives in `mod`
//! (Java DefineSpriteTag.java:164).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::csm_settings_tag::CsmSettingsTag;
use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use crate::flash::tags::define_scaling_grid_tag::DefineScalingGridTag;
use crate::flash::tags::define_scene_and_frame_label_data_tag::DefineSceneAndFrameLabelDataTag;
use crate::flash::tags::define_sprite_tag::DefineSpriteTag;
use crate::flash::tags::do_abc_tag::DoAbcTag;
use crate::flash::tags::do_abc2_tag::DoAbc2Tag;
use crate::flash::tags::do_action_tag::DoActionTag;
use crate::flash::tags::do_init_action_tag::DoInitActionTag;
use crate::flash::tags::export_assets_tag::ExportAssetsTag;
use crate::flash::tags::import_assets_tag::ImportAssetsTag;
use crate::flash::tags::import_assets2_tag::ImportAssets2Tag;
use crate::flash::tags::symbol_class_tag::SymbolClassTag;

use super::simple::hex_to_bytes;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_output_stream::SwfOutputException;

/// DefineSpriteTag.getData (:144) over sub-tags
/// written through `write_tag` (position-aware,
/// like Java `sos.writeTags`).
pub fn write_define_sprite(
    tag: &DefineSpriteTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sprite_id)?;
    sos.write_ui16(tag.frame_count)?;
    for sub in &tag.sub_tags {
        sub.write_tag(sos)?;
    }
    if tag.has_end_tag {
        sos.write_ui16(0)?;
    }
    Ok(())
}

/// DefineSpriteTag.getDataNoScript head (:164):
/// writes id/frameCount; the caller (`mod`)
/// emits the filtered sub-tags + End trailer.
pub fn write_define_sprite_header(
    tag: &DefineSpriteTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sprite_id)?;
    sos.write_ui16(tag.frame_count)
}

/// DoABCTag.getData (:89): `abc.saveToStream`
/// re-encodes the decoded model (in-tree
/// `ash_abc_core::structured::encode_abc`); the raw
/// payload is the fallback for model-less tags.
pub fn write_do_abc(tag: &DoAbcTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_abc_payload(tag.abc.as_ref(), &tag.abc_data, sos)
}

/// DoABC2Tag.getData (:110) payload half
/// (`abc.saveToStream`, same fallback).
fn write_abc_payload(
    abc: Option<&ash_abc_core::structured::Abc>,
    raw: &ByteArrayRange,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    if let Some(model) = abc {
        let encoded = ash_abc_core::structured::encode_abc(model)
            .map_err(|ex| SwfOutputException::Message(ex.to_string()))?;
        sos.write_bytes(&encoded);
    } else {
        sos.write_range(raw);
    }
    Ok(())
}

/// DoABC2Tag.getData (:110).
pub fn write_do_abc2(tag: &DoAbc2Tag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui32(tag.flags)?;
    sos.write_string(&tag.name)?;
    write_abc_payload(tag.abc.as_ref(), &tag.abc_data, sos)
}

/// DoActionTag.getData (:123).
pub fn write_do_action(tag: &DoActionTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_range(&tag.action_bytes);
    Ok(())
}

/// DoInitActionTag.getData (:124).
pub fn write_do_init_action(
    tag: &DoInitActionTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sprite_id)?;
    sos.write_range(&tag.action_bytes);
    Ok(())
}

/// DefineBinaryDataTag.getData (:168; Java field
/// `tag` is the character id).
pub fn write_define_binary_data(
    tag: &DefineBinaryDataTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui32(tag.reserved)?;
    sos.write_range(&tag.binary_data);
    Ok(())
}

/// DefineScalingGridTag.getData (:88).
pub fn write_define_scaling_grid(
    tag: &DefineScalingGridTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_rect(&tag.splitter)
}

/// ExportAssetsTag.getData (:120).
pub fn write_export_assets(
    tag: &ExportAssetsTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_name_tag_list(&tag.tags, &tag.names, sos)
}

/// SymbolClassTag.getData (:109).
pub fn write_symbol_class(tag: &SymbolClassTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    write_name_tag_list(&tag.tags, &tag.names, sos)
}

/// ImportAssetsTag.getData (:115).
pub fn write_import_assets(
    tag: &ImportAssetsTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_string(&tag.url)?;
    write_name_tag_list(&tag.tags, &tag.names, sos)
}

/// ImportAssets2Tag.getData (:130).
pub fn write_import_assets2(
    tag: &ImportAssets2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_string(&tag.url)?;
    sos.write_ui8(tag.download_now)?;
    if tag.has_digest == 1 && is_sha1_hex(&tag.sha1) {
        sos.write_ui8(1)?;
        sos.write_bytes(&hex_to_bytes(&tag.sha1));
    } else {
        sos.write_ui8(0)?;
    }
    write_name_tag_list(&tag.tags, &tag.names, sos)
}

fn is_sha1_hex(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn write_name_tag_list(
    tags: &[i32],
    names: &[String],
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(i32::try_from(tags.len()).unwrap_or(i32::MAX))?;
    for (tag_id, name) in tags.iter().zip(names) {
        sos.write_ui16(*tag_id)?;
        sos.write_string(name)?;
    }
    Ok(())
}

/// DefineSceneAndFrameLabelDataTag.getData (:111).
pub fn write_define_scene_and_frame_labels(
    tag: &DefineSceneAndFrameLabelDataTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_encoded_u32(i64::try_from(tag.scene_offsets.len()).unwrap_or(i64::MAX));
    for (offset, name) in tag.scene_offsets.iter().zip(&tag.scene_names) {
        sos.write_encoded_u32(*offset);
        sos.write_string(name)?;
    }
    sos.write_encoded_u32(i64::try_from(tag.frame_nums.len()).unwrap_or(i64::MAX));
    for (frame_num, name) in tag.frame_nums.iter().zip(&tag.frame_names) {
        sos.write_encoded_u32(*frame_num);
        sos.write_string(name)?;
    }
    Ok(())
}

/// CSMSettingsTag.getData (:106).
pub fn write_csm_settings(tag: &CsmSettingsTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.text_id)?;
    sos.write_ub(2, i64::from(tag.use_flash_type))?;
    sos.write_ub(3, i64::from(tag.grid_fit))?;
    sos.write_ub(3, i64::from(tag.reserved))?;
    sos.write_float(tag.thickness)?;
    sos.write_float(tag.sharpness)?;
    sos.write_ui8(tag.reserved2)
}
