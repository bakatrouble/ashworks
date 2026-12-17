// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: GFX tag family (Java
//! per-tag writers; citations inline).
//! DefineCompactedFont writes the retained raw
//! font blob and FontTextureInfo falls back to
//! the original payload until the GFxOutputStream
//! slice lands their field writers (FontType /
//! TEXGLYPH `write` via GFxOutputStream).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::gfx::define_compacted_font::DefineCompactedFont;
use crate::flash::tags::gfx::define_external_gradient::DefineExternalGradient;
use crate::flash::tags::gfx::define_external_image::DefineExternalImage;
use crate::flash::tags::gfx::define_external_image2::DefineExternalImage2;
use crate::flash::tags::gfx::define_external_sound::DefineExternalSound;
use crate::flash::tags::gfx::define_external_stream_sound::DefineExternalStreamSound;
use crate::flash::tags::gfx::define_gradient_map::DefineGradientMap;
use crate::flash::tags::gfx::define_sub_image::DefineSubImage;
use crate::flash::tags::gfx::exporter_info::ExporterInfo;
use crate::flash::tags::gfx::font_texture_info::FontTextureInfo;

/// DefineExternalGradient.getData (:60).
pub fn write_define_external_gradient(
    tag: &DefineExternalGradient,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.gradient_id)?;
    sos.write_ui16(tag.bitmaps_format)?;
    sos.write_ui16(tag.gradient_size)?;
    sos.write_net_string(&tag.file_name)
}

/// DefineGradientMap.getData (:49).
pub fn write_define_gradient_map(
    tag: &DefineGradientMap,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(i32::try_from(tag.indices.len()).unwrap_or(i32::MAX))?;
    for index in &tag.indices {
        sos.write_ui16(*index)?;
    }
    Ok(())
}

/// ExporterInfo.getData (:63). An empty
/// `code_offsets` writes no count word (Java
/// `null` case; a present zero count collapses
/// to absent — documented).
pub fn write_exporter_info(tag: &ExporterInfo, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.version)?;
    if tag.version >= 0x10a {
        sos.write_ui32(tag.flags)?;
    }
    sos.write_ui16(tag.bitmap_format)?;
    sos.write_net_string(&tag.prefix)?;
    sos.write_net_string(&tag.swf_name)?;
    if !tag.code_offsets.is_empty() {
        sos.write_ui16(i32::try_from(tag.code_offsets.len()).unwrap_or(i32::MAX))?;
        for offset in &tag.code_offsets {
            sos.write_ui32(*offset)?;
        }
    }
    Ok(())
}

/// DefineExternalImage.getData (:76).
pub fn write_define_external_image(
    tag: &DefineExternalImage,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.bitmap_format)?;
    sos.write_ui16(tag.target_width)?;
    sos.write_ui16(tag.target_height)?;
    sos.write_net_string(&tag.export_name)?;
    if !tag.short_format {
        let file_name = tag.file_name.clone().unwrap_or_default();
        sos.write_net_string(&file_name)?;
    }
    Ok(())
}

/// DefineExternalImage2.getData (:83).
pub fn write_define_external_image2(
    tag: &DefineExternalImage2,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.image_id)?;
    sos.write_ui16(tag.id_type)?;
    sos.write_ui16(tag.bitmap_format)?;
    sos.write_ui16(tag.target_width)?;
    sos.write_ui16(tag.target_height)?;
    sos.write_net_string(&tag.export_name)?;
    sos.write_net_string(&tag.file_name)?;
    if let Some(extra) = &tag.extra_data {
        sos.write_range(extra);
    }
    Ok(())
}

/// DefineSubImage.getData (:78).
pub fn write_define_sub_image(
    tag: &DefineSubImage,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.image_id)?;
    sos.write_ui16(tag.x1)?;
    sos.write_ui16(tag.y1)?;
    sos.write_ui16(tag.x2)?;
    sos.write_ui16(tag.y2)
}

/// DefineExternalSound.getData (:78; Java
/// `exportName` field is the file export name in
/// the port struct).
pub fn write_define_external_sound(
    tag: &DefineExternalSound,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui16(tag.sound_format)?;
    sos.write_ui16(tag.bits)?;
    sos.write_ui16(tag.channels)?;
    sos.write_ui32(tag.sample_rate)?;
    sos.write_ui32(tag.sample_count)?;
    sos.write_ui32(tag.seek_sample)?;
    sos.write_net_string(&tag.file_export_name)?;
    sos.write_net_string(&tag.file_name)
}

/// DefineExternalStreamSound.getData (:84).
pub fn write_define_external_stream_sound(
    tag: &DefineExternalStreamSound,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.sound_format)?;
    sos.write_ui16(tag.bits)?;
    sos.write_ui16(tag.channels)?;
    sos.write_ui32(tag.sample_rate)?;
    sos.write_ui32(tag.sample_count)?;
    sos.write_ui32(tag.seek_sample)?;
    sos.write_ui32(tag.start_frame)?;
    sos.write_ui32(tag.last_frame)?;
    sos.write_net_string(&tag.file_name)
}

/// DefineCompactedFont.getData (:71): font id +
/// retained raw blob (field writers for the
/// parsed `fonts` land with GFxOutputStream).
pub fn write_define_compacted_font(
    tag: &DefineCompactedFont,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.font_id)?;
    sos.write_range(&tag.font_data);
    Ok(())
}

/// FontTextureInfo.getData (:73): interim
/// original-payload fallback (header-only field
/// write would corrupt tex-glyph/font bodies);
/// replaced by GFxOutputStream field writers.
pub fn write_font_texture_info(
    tag: &FontTextureInfo,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    if let Some(original) = tag.tag.get_original_data() {
        sos.write_bytes(&original);
    }
    Ok(())
}
