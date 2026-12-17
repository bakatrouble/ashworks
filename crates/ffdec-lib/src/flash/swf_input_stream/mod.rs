// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.SWFInputStream`:
//! byte-slice cursor with bit reading and the
//! primitive SWF type readers. Bit-level readers
//! live in the `bit_reads` submodule.
//!
//! Documented deviations:
//! - DumpInfo `name` parameters and progress
//!   listeners are dropped (no dump-tree/progress
//!   port; same stance as the decode slice).
//! - Charset is always UTF-8 (lossy decode); SWF
//!   charset detection lands with the `SWF` port.
//! - `readAmf3Object` and byte-range reads are
//!   deferred (AMF3/`ByteArrayRange` ports pending).
//!   Zlib byte reads are ported (flate2).
//! - The `InputStream` constructor (old-GFX hack)
//!   is not ported: byte slices only.
//! - Negative seek clamps to 0 (Java delegates to
//!   `MemoryInputStream.seek`).
//! - Tag dispatch (`readNextTag` and friends) is
//!   deferred to the tag-model slice.

pub mod bit_reads;
pub mod button_reads;
pub mod filter_reads;
pub mod morph_reads;
pub mod shape_reads;
pub mod text_reads;
pub mod text_record_reads;

use crate::flash::end_of_stream_exception::EndOfStreamException;

/// SWF input stream (Java `SWFInputStream` core).
#[derive(Debug, Clone)]
pub struct SwfInputStream<'a> {
    /// Backing bytes (Java `data`/`is`).
    data: &'a [u8],
    /// Byte position (Java `is.getPos()`).
    pos: usize,
    /// Bit position 0..8 (Java `bitPos`).
    bit_pos: u32,
    /// Temporary byte (Java `tempByte`).
    temp_byte: u8,
}

impl<'a> SwfInputStream<'a> {
    /// Constructs over a byte slice (Java
    /// `(SWF, byte[])` constructor).
    #[must_use]
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bit_pos: 0,
            temp_byte: 0,
        }
    }

    /// Gets position in bytes (Java `getPos`).
    #[must_use]
    pub fn get_pos(&self) -> i64 {
        i64::try_from(self.pos).unwrap_or(i64::MAX)
    }

    /// Sets position in bytes (Java `seek`).
    pub fn seek(&mut self, pos: i64) {
        self.pos = usize::try_from(pos).unwrap_or(0);
    }

    /// Remaining bytes (Java `available`).
    #[must_use]
    pub fn available(&self) -> i64 {
        i64::try_from(self.data.len() - self.pos).unwrap_or(i64::MAX)
    }

    /// Aligns reading on byte (Java `alignByte`).
    pub fn align_byte(&mut self) {
        self.bit_pos = 0;
    }

    /// Reads one byte, resetting bit position
    /// (Java `readEx`).
    pub fn read_ex(&mut self) -> Result<u8, EndOfStreamException> {
        self.bit_pos = 0;
        self.read_no_bit_reset()
    }

    /// Reads one byte without bit reset (Java
    /// `readNoBitReset`).
    pub fn read_no_bit_reset(&mut self) -> Result<u8, EndOfStreamException> {
        let byte = self.data.get(self.pos).copied();
        match byte {
            Some(byte) => {
                self.pos += 1;
                Ok(byte)
            }
            None => Err(EndOfStreamException::new()),
        }
    }

    /// Reads one UI8 (Java `readUI8`).
    pub fn read_ui8(&mut self) -> Result<i32, EndOfStreamException> {
        Ok(i32::from(self.read_ex()?))
    }

    /// Reads one null-terminated string (Java
    /// `readString`; UTF-8 lossy — see module doc).
    pub fn read_string(&mut self) -> Result<String, EndOfStreamException> {
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let byte = self.read_ex()?;
            if byte == 0 {
                break;
            }
            bytes.push(byte);
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Reads one netstring (Java `readNetString`;
    /// UTF-8 lossy — see module doc).
    pub fn read_net_string(&mut self) -> Result<String, EndOfStreamException> {
        let length = i64::from(self.read_ex()?);
        let bytes = self.read_bytes_internal_ex(length)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Reads one UI32 (Java `readUI32`).
    pub fn read_ui32(&mut self) -> Result<i64, EndOfStreamException> {
        self.read_ui32_internal()
    }

    /// Java `readUI32Internal` (little-endian).
    fn read_ui32_internal(&mut self) -> Result<i64, EndOfStreamException> {
        Ok(i64::from(self.read_ex()?)
            + (i64::from(self.read_ex()?) << 8)
            + (i64::from(self.read_ex()?) << 16)
            + (i64::from(self.read_ex()?) << 24))
    }

    /// Reads one UI16 (Java `readUI16`).
    pub fn read_ui16(&mut self) -> Result<i32, EndOfStreamException> {
        self.read_ui16_internal()
    }

    /// Java `readUI16Internal` (little-endian).
    fn read_ui16_internal(&mut self) -> Result<i32, EndOfStreamException> {
        Ok(i32::from(self.read_ex()?) + (i32::from(self.read_ex()?) << 8))
    }

    /// Reads one UI24 (Java `readUI24`).
    pub fn read_ui24(&mut self) -> Result<i32, EndOfStreamException> {
        Ok(i32::from(self.read_ex()?)
            + (i32::from(self.read_ex()?) << 8)
            + (i32::from(self.read_ex()?) << 16))
    }

    /// Reads one SI32 (Java `readSI32`).
    pub fn read_si32(&mut self) -> Result<i64, EndOfStreamException> {
        self.read_si32_internal()
    }

    /// Java `readSI32Internal` (sign-extended
    /// little-endian).
    fn read_si32_internal(&mut self) -> Result<i64, EndOfStreamException> {
        let uval: i64 = i64::from(self.read_ex()?)
            + (i64::from(self.read_ex()?) << 8)
            + (i64::from(self.read_ex()?) << 16)
            + (i64::from(self.read_ex()?) << 24);
        if uval >= 0x8000_0000 {
            return Ok(-(((!uval) & 0xffff_ffff) + 1));
        }
        Ok(uval)
    }

    /// Reads one SI16 (Java `readSI16`).
    pub fn read_si16(&mut self) -> Result<i32, EndOfStreamException> {
        self.read_si16_internal()
    }

    /// Java `readSI16Internal`.
    fn read_si16_internal(&mut self) -> Result<i32, EndOfStreamException> {
        let uval: i32 = i32::from(self.read_ex()?) + (i32::from(self.read_ex()?) << 8);
        if uval >= 0x8000 {
            return Ok(-(((!uval) & 0xffff) + 1));
        }
        Ok(uval)
    }

    /// Reads one SI8 (Java `readSI8`).
    pub fn read_si8(&mut self) -> Result<i32, EndOfStreamException> {
        self.read_si8_internal()
    }

    /// Java `readSI8Internal`.
    fn read_si8_internal(&mut self) -> Result<i32, EndOfStreamException> {
        let uval: i32 = i32::from(self.read_ex()?);
        if uval >= 0x80 {
            return Ok(-(((!uval) & 0xff) + 1));
        }
        Ok(uval)
    }

    /// Reads one FIXED (16.16) value (Java
    /// `readFIXED`).
    #[allow(
        clippy::cast_precision_loss,
        reason = "Java divides the SI32 by 2^16 in double precision the same way"
    )]
    pub fn read_fixed(&mut self) -> Result<f64, EndOfStreamException> {
        let si = self.read_si32_internal()?;
        Ok(si as f64 / f64::from(1 << 16))
    }

    /// Reads one FIXED8 (8.8 signed) value (Java
    /// `readFIXED8`).
    #[allow(
        clippy::cast_precision_loss,
        reason = "Java divides the SI16 by 2^8 in float precision; SI16 is exact in f32 mantissa only up to 2^24 — same rounding as Java"
    )]
    pub fn read_fixed8(&mut self) -> Result<f32, EndOfStreamException> {
        let si = self.read_si16_internal()?;
        Ok(si as f32 / 256.0)
    }

    /// Reads one UFIXED8 (8.8 unsigned) value
    /// (Java `readUFIXED8`).
    #[allow(
        clippy::cast_precision_loss,
        reason = "Java divides the UI16 by 2^8 in float precision — same rounding as Java"
    )]
    pub fn read_ufixed8(&mut self) -> Result<f32, EndOfStreamException> {
        let si = self.read_ui16_internal()?;
        Ok(si as f32 / 256.0)
    }

    /// Java `readLong` as raw bits (byte order is
    /// the Java middle-endian assembly, preserved).
    fn read_long_bits(&mut self) -> Result<u64, EndOfStreamException> {
        let buf = self.read_bytes_internal_ex(8)?;
        Ok((u64::from(buf[3]) << 56)
            | (u64::from(buf[2]) << 48)
            | (u64::from(buf[1]) << 40)
            | (u64::from(buf[0]) << 32)
            | (u64::from(buf[7]) << 24)
            | (u64::from(buf[6]) << 16)
            | (u64::from(buf[5]) << 8)
            | u64::from(buf[4]))
    }

    /// Reads one DOUBLE (Java `readDOUBLE`).
    pub fn read_double(&mut self) -> Result<f64, EndOfStreamException> {
        Ok(f64::from_bits(self.read_long_bits()?))
    }

    /// Reads one FLOAT (Java `readFLOAT`).
    pub fn read_float(&mut self) -> Result<f32, EndOfStreamException> {
        let val = self.read_ui32_internal()?;
        #[allow(
            clippy::cast_sign_loss,
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UI32 long before intBitsToFloat (low 32 bits)"
        )]
        let bits = val as u32;
        Ok(f32::from_bits(bits))
    }

    /// Reads one FLOAT16 (Java `readFLOAT16`).
    pub fn read_float16(&mut self) -> Result<f32, EndOfStreamException> {
        let val = self.read_ui16_internal()?;
        Ok(Self::int16_bits_to_float(val))
    }

    /// Reads one RGB value (Java `readRGB`).
    pub fn read_rgb(&mut self) -> Result<crate::flash::types::rgb::Rgb, EndOfStreamException> {
        Ok(crate::flash::types::rgb::Rgb::new(
            self.read_ui8()?,
            self.read_ui8()?,
            self.read_ui8()?,
        ))
    }

    /// Converts 16-bit int to FLOAT16 (Java static
    /// `int16BitsToFloat`).
    #[must_use]
    pub fn int16_bits_to_float(val: i32) -> f32 {
        let sign = (val & 0x8000) << 16;
        let mut mantissa = val & 0x3ff;
        let exp = (val >> 10) & 0x1f;
        let float_bits: i32 = if exp == 0 {
            if mantissa == 0 {
                sign
            } else {
                let mut unbiased_exp: i32 = -14;
                while (mantissa & 0x400) == 0 {
                    mantissa <<= 1;
                    unbiased_exp -= 1;
                }
                mantissa &= 0x3ff;
                sign | ((unbiased_exp + 127) << 23) | (mantissa << 13)
            }
        } else if exp == 0x1f {
            sign | 0x7f80_0000 | (mantissa << 13)
        } else {
            sign | ((exp + 127 - 15) << 23) | (mantissa << 13)
        };
        f32::from_bits(float_bits.cast_unsigned())
    }

    /// Reads bytes (Java `readBytesEx`).
    pub fn read_bytes_ex(&mut self, count: i64) -> Result<Vec<u8>, EndOfStreamException> {
        self.read_bytes_internal_ex(count)
    }

    /// Reads bytes, truncating at end of stream
    /// (Java `readBytes`; SEVERE log skipped).
    #[must_use]
    pub fn read_bytes(&mut self, count: i32) -> Vec<u8> {
        let mut ret: Vec<u8> = Vec::new();
        for _ in 0..count {
            match self.read_ex() {
                Ok(byte) => ret.push(byte),
                Err(_) => break,
            }
        }
        ret
    }

    /// Java `readBytesInternalEx`.
    pub(crate) fn read_bytes_internal_ex(
        &mut self,
        count: i64,
    ) -> Result<Vec<u8>, EndOfStreamException> {
        if count <= 0 {
            return Ok(Vec::new());
        }
        self.bit_pos = 0;
        let count_usize = usize::try_from(count).unwrap_or(usize::MAX);
        if self.data.len() - self.pos < count_usize {
            return Err(EndOfStreamException::new());
        }
        let ret = self.data[self.pos..self.pos + count_usize].to_vec();
        self.pos += count_usize;
        Ok(ret)
    }

    /// Skips bytes (Java `skipBytesEx`).
    pub fn skip_bytes_ex(&mut self, count: i64) -> Result<(), EndOfStreamException> {
        if count <= 0 {
            return Ok(());
        }
        self.bit_pos = 0;
        let count_usize = usize::try_from(count).unwrap_or(usize::MAX);
        self.pos = self.pos.saturating_add(count_usize);
        if self.pos > self.data.len() {
            return Err(EndOfStreamException::new());
        }
        Ok(())
    }

    /// Skips bytes, swallowing end-of-stream
    /// (Java `skipBytes`; SEVERE log skipped).
    pub fn skip_bytes(&mut self, count: i64) {
        let _ = self.skip_bytes_ex(count);
    }

    /// Reads count bytes and zlib-inflates them
    /// (Java `readBytesZlib`).
    pub fn read_bytes_zlib(
        &mut self,
        count: i64,
    ) -> Result<Vec<u8>, crate::flash::swf_open_exception::SwfOpenException> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let data = self
            .read_bytes_internal_ex(count)
            .map_err(|end| crate::flash::swf_open_exception::SwfOpenException::new(&end.message))?;
        Self::uncompress_byte_array(&data, 0, data.len())
    }

    /// Java static `SWFInputStream.uncompressByteArray`.
    pub fn uncompress_byte_array(
        data: &[u8],
        offset: usize,
        length: usize,
    ) -> Result<Vec<u8>, crate::flash::swf_open_exception::SwfOpenException> {
        use std::io::Read as _;
        let slice = data
            .get(offset..offset.saturating_add(length))
            .unwrap_or(&[]);
        let mut decoder = flate2::read::ZlibDecoder::new(slice);
        let mut out: Vec<u8> = Vec::new();
        decoder.read_to_end(&mut out).map_err(|_| {
            crate::flash::swf_open_exception::SwfOpenException::new("Invalid compressed data")
        })?;
        Ok(out)
    }
}
