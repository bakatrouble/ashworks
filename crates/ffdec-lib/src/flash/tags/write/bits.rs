// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getData` writers: image/bits family (Java
//! per-tag `getData`; citations inline). Payload
//! ranges are the parsed raw bytes, matching
//! upstream's stored-range writes.

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use crate::flash::tags::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use crate::flash::tags::define_bits_jpeg4_tag::DefineBitsJpeg4Tag;
use crate::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use crate::flash::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use crate::flash::tags::define_bits_tag::DefineBitsTag;

/// DefineBitsTag.getData (:94).
pub fn write_define_bits(tag: &DefineBitsTag, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_range(&tag.jpeg_data);
    Ok(())
}

/// DefineBitsLosslessTag.getData (:135).
pub fn write_define_bits_lossless(
    tag: &DefineBitsLosslessTag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_lossless_header(
        tag.character_id,
        tag.bitmap_format,
        tag.bitmap_width,
        tag.bitmap_height,
        tag.bitmap_color_table_size,
        sos,
    )?;
    sos.write_range(&tag.zlib_bitmap_data);
    Ok(())
}

/// DefineBitsLossless2Tag.getData (:132).
pub fn write_define_bits_lossless2(
    tag: &DefineBitsLossless2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    write_lossless_header(
        tag.character_id,
        tag.bitmap_format,
        tag.bitmap_width,
        tag.bitmap_height,
        tag.bitmap_color_table_size,
        sos,
    )?;
    sos.write_range(&tag.zlib_bitmap_data);
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java field order for the lossless header"
)]
fn write_lossless_header(
    character_id: i32,
    bitmap_format: i32,
    bitmap_width: i32,
    bitmap_height: i32,
    bitmap_color_table_size: i32,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(character_id)?;
    sos.write_ui8(bitmap_format)?;
    sos.write_ui16(bitmap_width)?;
    sos.write_ui16(bitmap_height)?;
    if bitmap_format == DefineBitsLosslessTag::FORMAT_8BIT_COLORMAPPED {
        sos.write_ui8(bitmap_color_table_size)?;
    }
    Ok(())
}

/// DefineBitsJPEG2Tag.getData (:100).
pub fn write_define_bits_jpeg2(
    tag: &DefineBitsJpeg2Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_range(&tag.image_data);
    Ok(())
}

/// DefineBitsJPEG3Tag.getData (:112).
pub fn write_define_bits_jpeg3(
    tag: &DefineBitsJpeg3Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui32(i64::from(tag.image_data.get_length()))?;
    sos.write_range(&tag.image_data);
    sos.write_range(&tag.bitmap_alpha_data);
    Ok(())
}

/// DefineBitsJPEG4Tag.getData (:116).
pub fn write_define_bits_jpeg4(
    tag: &DefineBitsJpeg4Tag,
    sos: &mut SwfOutputStream,
) -> SwfOutputResult<()> {
    sos.write_ui16(tag.character_id)?;
    sos.write_ui32(i64::from(tag.image_data.get_length()) + 2)?;
    sos.write_ui16(tag.deblock_param)?;
    sos.write_range(&tag.image_data);
    sos.write_range(&tag.bitmap_alpha_data);
    Ok(())
}
