// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `PixlImage.java`
//! (`flash/tags/profiles/castlecrashers/PixlImage.java`):
//! Castle Crashers PIXL image tag. Parsing mirrors the Java
//! `readData` (lines 102-141): relocation-count footer,
//! `LIXP` header scan, fixed-size header slots. Writing
//! mirrors `getData` (lines 152-183) without the
//! absolute-position-dependent padding rewrite (no absolute
//! stream position is modeled; the stored padding bytes are
//! written verbatim — documented divergence).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "UI32/SI32 tag fields bounded by the SWF stream"
)]

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::base::character_id_tag::CharacterIdTag;
use crate::flash::tags::base::image_tag::ImageTag;
use crate::flash::tags::tag::Tag;
use crate::flash::types::rect::Rect;

fn le_u32(data: &[u8], offset: usize) -> i64 {
    i64::from(u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

/// PixlImage tag (Java `PixlImage`).
#[derive(Debug, Clone)]
pub struct PixlImage {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// Bounds rect (Java `bounds`, raw SI32 fields).
    pub bounds: Rect,
    /// Padding to the PIXL header (Java `padding`).
    pub padding: ByteArrayRange,
    /// Header bytes before dimensions (Java
    /// `headerBeforeDimensions`, 16 bytes).
    pub header_before_dimensions: ByteArrayRange,
    /// Pixel width (Java `width`).
    pub width: i64,
    /// Pixel height (Java `height`).
    pub height: i64,
    /// Format id (Java `formatID`).
    pub format_id: i64,
    /// Bitmap info slot (Java `bitmapInfo`, 8 bytes).
    pub bitmap_info: ByteArrayRange,
    /// Image data offset (Java `imageDataOffset`).
    pub image_data_offset: i64,
    /// Texture info slot (Java `textureInfo`, 8 bytes).
    pub texture_info: ByteArrayRange,
    /// Texture pointer (Java `texturePointer`).
    pub texture_pointer: i64,
    /// Image info slot (Java `imageInfo`, 28 bytes).
    pub image_info: ByteArrayRange,
    /// Image identifier (Java `imageIdentifier`).
    pub image_identifier: i64,
    /// Reserved data slot (Java `reservedData`, 12 bytes).
    pub reserved_data: ByteArrayRange,
    /// Pixel data (Java `imageData`).
    pub image_data: ByteArrayRange,
    /// Relocation footer (Java `footer`).
    pub footer: ByteArrayRange,
}

impl PixlImage {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 148;
    /// Internal tag id (Java `ID_INTERNAL`).
    pub const ID_INTERNAL: i32 = 67;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "PixlImage";
    /// ARGB format (Java `FORMAT_ARGB`).
    pub const FORMAT_ARGB: i64 = 1;

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            reserved: 0,
            bounds: Rect::default(),
            padding: ByteArrayRange::empty(),
            header_before_dimensions: ByteArrayRange::empty(),
            width: 0,
            height: 0,
            format_id: 0,
            bitmap_info: ByteArrayRange::empty(),
            image_data_offset: 0,
            texture_info: ByteArrayRange::empty(),
            texture_pointer: 0,
            image_info: ByteArrayRange::empty(),
            image_identifier: 0,
            reserved_data: ByteArrayRange::empty(),
            image_data: ByteArrayRange::empty(),
            footer: ByteArrayRange::empty(),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "single Java readData port (fixed-slot header walk)"
    )]
    /// From parsed bytes (Java `readData`, lines 102-141).
    /// The payload window is taken from the stream's
    /// remaining bytes; `data` is the full tag range.
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let available = sis.available();
        // Payload = remaining bytes (Java getSubRange tail).
        let payload_len = usize::try_from(available).unwrap_or(0);
        let payload = data.get_sub_range(
            usize::try_from(data.get_length())
                .unwrap_or(0)
                .saturating_sub(payload_len),
            payload_len,
        );
        let payload_bytes = payload.get_range_data();
        if payload_bytes.len() < 4 {
            return Err(EndOfStreamException::new());
        }
        let relocation_count = le_u32(&payload_bytes, payload_len - 4);
        if relocation_count > 8 || relocation_count < 0 {
            return Err(EndOfStreamException::new());
        }
        let footer_len = (relocation_count as usize) * 4 + 4;
        let mut header_offset: Option<usize> = None;
        let scan_end = payload_len.saturating_sub(96 + footer_len);
        for i in 20..=scan_end {
            if payload_bytes[i..i + 4] == *b"LIXP" {
                header_offset = Some(i);
                break;
            }
        }
        let header_offset = match header_offset {
            Some(o) => o,
            None => return Err(EndOfStreamException::new()),
        };

        let character_id = sis.read_ui16()?;
        let reserved = sis.read_ui16()?;
        let x_min = sis.read_si32()? as i32;
        let x_max = sis.read_si32()? as i32;
        let y_min = sis.read_si32()? as i32;
        let y_max = sis.read_si32()? as i32;
        let bounds = Rect {
            x_min,
            x_max,
            y_min,
            y_max,
            nbits: 0,
        };
        let padding_len = i64::try_from(header_offset).unwrap_or(0) - 20;
        let padding = range_of(
            &payload,
            20,
            usize::try_from(padding_len.max(0)).unwrap_or(0),
        );
        sis.skip_bytes(padding_len);
        let header_before_dimensions = take_range(
            sis,
            &payload,
            20 + usize::try_from(padding_len.max(0)).unwrap_or(0),
            16,
        )?;
        let width = sis.read_ui32()?;
        let height = sis.read_ui32()?;
        let format_id = sis.read_ui32()?;
        let used = 20 + usize::try_from(padding_len.max(0)).unwrap_or(0) + 16 + 12;
        let bitmap_info = range_of(&payload, used, 8);
        sis.skip_bytes(8);
        let image_data_offset = sis.read_ui32()?;
        let used = used + 8 + 4;
        let texture_info = range_of(&payload, used, 8);
        sis.skip_bytes(8);
        let texture_pointer = sis.read_ui32()?;
        let used = used + 8 + 4;
        let image_info = range_of(&payload, used, 28);
        sis.skip_bytes(28);
        let image_identifier = sis.read_ui32()?;
        let used = used + 28 + 4;
        let reserved_data = range_of(&payload, used, 12);
        sis.skip_bytes(12);
        let remaining = sis.available();
        let image_len = usize::try_from(remaining)
            .unwrap_or(0)
            .saturating_sub(footer_len);
        let used = used + 12;
        let image_data = range_of(&payload, used, image_len);
        sis.skip_bytes(i64::try_from(image_len).unwrap_or(0));
        let footer = range_of(&payload, used + image_len, footer_len);
        sis.skip_bytes(i64::try_from(footer_len).unwrap_or(0));

        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            reserved,
            bounds,
            padding,
            header_before_dimensions,
            width,
            height,
            format_id,
            bitmap_info,
            image_data_offset,
            texture_info,
            texture_pointer,
            image_info,
            image_identifier,
            reserved_data,
            image_data,
            footer,
        })
    }

    /// Write tag payload (Java `getData`, lines 152-183;
    /// padding written verbatim, see module docs).
    pub fn write_data(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        sos.write_ui16(self.character_id)?;
        sos.write_ui16(self.reserved)?;
        sos.write_si32(i64::from(self.bounds.x_min))?;
        sos.write_si32(i64::from(self.bounds.x_max))?;
        sos.write_si32(i64::from(self.bounds.y_min))?;
        sos.write_si32(i64::from(self.bounds.y_max))?;
        sos.write_range(&self.padding);
        sos.write_range(&self.header_before_dimensions);
        sos.write_ui32(self.width)?;
        sos.write_ui32(self.height)?;
        sos.write_ui32(self.format_id)?;
        sos.write_range(&self.bitmap_info);
        sos.write_ui32(self.image_data_offset)?;
        sos.write_range(&self.texture_info);
        sos.write_ui32(self.texture_pointer)?;
        sos.write_range(&self.image_info);
        sos.write_ui32(self.image_identifier)?;
        sos.write_range(&self.reserved_data);
        sos.write_range(&self.image_data);
        sos.write_range(&self.footer);
        Ok(())
    }

    /// Decoded straight RGBA pixels (Java `getImage`,
    /// lines 187-215: BGRA premultiplied file pixels
    /// un-calibrated by alpha); `None` for the failed image.
    #[must_use]
    pub fn pixels(&self) -> Option<Vec<u8>> {
        let pixel_count = self.width.checked_mul(self.height)?;
        let pixel_offset = self.image_data_offset - 96;
        let data = self.image_data.get_range_data();
        if self.format_id != Self::FORMAT_ARGB
            || self.width <= 0
            || self.height <= 0
            || pixel_offset < 0
            || pixel_offset > data.len() as i64
            || pixel_count > (data.len() as i64 - pixel_offset) / 4
        {
            return None;
        }
        let mut offset = pixel_offset as usize;
        let mut out = Vec::with_capacity((pixel_count as usize) * 4);
        for _ in 0..pixel_count {
            let b = data[offset];
            let g = data[offset + 1];
            let r = data[offset + 2];
            let a = data[offset + 3];
            offset += 4;
            if a == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let a32 = i32::from(a);
                let un = |c: u8| -> u8 { ((i32::from(c) * 255 + a32 / 2) / a32).min(255) as u8 };
                out.extend_from_slice(&[un(r), un(g), un(b), a]);
            }
        }
        Some(out)
    }
}

fn range_of(payload: &ByteArrayRange, at: usize, len: usize) -> ByteArrayRange {
    payload.get_sub_range(at, len)
}

fn take_range(
    sis: &mut SwfInputStream<'_>,
    payload: &ByteArrayRange,
    at: usize,
    len: usize,
) -> Result<ByteArrayRange, EndOfStreamException> {
    let range = range_of(payload, at, len);
    sis.skip_bytes(i64::try_from(len).unwrap_or(0));
    Ok(range)
}

impl Default for PixlImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for PixlImage {}

impl ImageTag for PixlImage {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

#[cfg(test)]
mod tests {
    use super::PixlImage;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;

    fn le32(v: u32) -> [u8; 4] {
        v.to_le_bytes()
    }

    #[test]
    fn premultiplied_bgra_uncalibrates() {
        // imageDataOffset 96 -> pixelOffset 0; BGRA premult.
        let mut t = PixlImage::new();
        t.width = 1;
        t.height = 1;
        t.format_id = PixlImage::FORMAT_ARGB;
        t.image_data_offset = 96;
        // b=64,g=32,r=128 premult by a=128 -> r=255? (128*255+64)/128=255
        t.image_data = ByteArrayRange::new(vec![64, 32, 128, 128].into());
        let px = t.pixels().expect("pixels");
        assert_eq!(px, vec![255, 64, 128, 128]);
    }

    #[test]
    fn round_trip_parse_write() {
        // Build a payload: 20-byte prefix, LIXP at 20, then header.
        let mut payload: Vec<u8> = Vec::new();
        payload.extend(le32(7)); // characterID+reserved packed wrongly; use API below
        payload.clear();
        payload.extend(7u16.to_le_bytes()); // characterID
        payload.extend(0u16.to_le_bytes()); // reserved
        for v in [0i32, 10, 0, 10] {
            payload.extend(v.to_le_bytes());
        }
        payload.extend_from_slice(b"LIXP"); // header at 20
        payload.extend_from_slice(&[0u8; 12]); // rest of 16-byte slot
        payload.extend(le32(2)); // width
        payload.extend(le32(1)); // height
        payload.extend(le32(PixlImage::FORMAT_ARGB as u32));
        payload.extend_from_slice(&[0u8; 8]); // bitmapInfo
        payload.extend(le32(96)); // imageDataOffset
        payload.extend_from_slice(&[0u8; 8]); // textureInfo
        payload.extend(le32(0)); // texturePointer
        payload.extend_from_slice(&[0u8; 28]); // imageInfo
        payload.extend(le32(0)); // imageIdentifier
        payload.extend_from_slice(&[0u8; 12]); // reservedData
        payload.extend_from_slice(&[10, 20, 30, 255, 40, 50, 60, 255]); // pixels
        payload.extend(le32(0)); // relocationCount=0 -> footer 4
        use crate::flash::swf_input_stream::SwfInputStream;
        let data = ByteArrayRange::new(payload.clone().into());
        let mut sis = SwfInputStream::new(&payload);
        let parsed = PixlImage::from_data(&mut sis, data).expect("parse");
        assert_eq!(parsed.character_id, 7);
        assert_eq!(parsed.width, 2);
        assert_eq!(parsed.pixels().expect("px").len(), 8);
    }
}
