// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.GFxInputStream`
//! over a windowed byte cursor (Java wraps a
//! `MemoryInputStream`). Dump levels are
//! dropped (no DumpInfo port, as elsewhere);
//! return types mirror Java (`UI8`/`SI16` ->
//! `i32`, `UI32`/`UI30` -> `i64`).

use std::sync::Arc;

use crate::end_of_stream_exception::EndOfStreamException;
use crate::numconv::byte_array_range::ByteArrayRange;
use crate::numconv::utf8_codec::utf8_decode;

/// Seekable GFx byte reader (Java
/// `GFxInputStream`).
#[derive(Debug, Clone)]
pub struct GFxInputStream {
    data: Arc<[u8]>,
    pos: usize,
    end: usize,
}

impl GFxInputStream {
    /// Cursor over a byte-array window (Java
    /// `MemoryInputStream` over the tag data).
    #[must_use]
    pub fn new(range: &ByteArrayRange) -> Self {
        let pos = range.window_pos();
        let end = pos
            .saturating_add(range.window_length())
            .min(range.get_array().len());
        Self {
            data: range.array_arc(),
            pos,
            end,
        }
    }

    /// Cursor over a whole array at position 0.
    #[must_use]
    pub fn from_array(data: Arc<[u8]>) -> Self {
        let end = data.len();
        Self { data, pos: 0, end }
    }

    /// Absolute cursor position (Java `getPos`).
    #[must_use]
    pub fn get_pos(&self) -> i64 {
        i64::try_from(self.pos).unwrap_or(i64::MAX)
    }

    /// Seeks to an absolute position (Java
    /// `setPos`); negative positions clamp to 0
    /// (documented deviation).
    pub fn set_pos(&mut self, pos: i64) {
        self.pos = usize::try_from(pos.max(0)).unwrap_or(usize::MAX);
    }

    /// Bytes remaining in the window (Java
    /// `available`).
    #[must_use]
    pub fn available(&self) -> i64 {
        i64::try_from(self.end.saturating_sub(self.pos)).unwrap_or(i64::MAX)
    }

    fn read_byte(&mut self) -> Result<u8, EndOfStreamException> {
        if self.pos >= self.end {
            return Err(EndOfStreamException::new());
        }
        let byte = self.data[self.pos];
        self.pos += 1;
        Ok(byte)
    }

    /// Reads `count` bytes (Java `readBytes`).
    pub fn read_bytes(&mut self, count: usize) -> Result<Vec<u8>, EndOfStreamException> {
        let mut result =
            Vec::with_capacity(count.min(usize::try_from(self.available()).unwrap_or(0)));
        for _ in 0..count {
            result.push(self.read_byte()?);
        }
        Ok(result)
    }

    /// Skips `count` bytes (Java bulk `read`
    /// into a discard buffer).
    pub fn skip_bytes(&mut self, count: usize) -> Result<(), EndOfStreamException> {
        self.pos = self
            .pos
            .checked_add(count)
            .ok_or_else(EndOfStreamException::new)?;
        if self.pos > self.end {
            return Err(EndOfStreamException::new());
        }
        Ok(())
    }

    /// UI8 (Java `readUI8`).
    pub fn read_ui8(&mut self) -> Result<i32, EndOfStreamException> {
        Ok(i32::from(self.read_byte()?))
    }

    /// UI16 little-endian (Java `readUI16`).
    pub fn read_ui16(&mut self) -> Result<i32, EndOfStreamException> {
        let value = i32::from(self.read_byte()?) + (i32::from(self.read_byte()?) << 8);
        Ok(value)
    }

    /// SI16 little-endian (Java `readSI16`
    /// sign-extension formula).
    pub fn read_si16(&mut self) -> Result<i32, EndOfStreamException> {
        let uval = i32::from(self.read_byte()?) + (i32::from(self.read_byte()?) << 8);
        if uval >= 0x8000 {
            Ok(-(((!uval) & 0xffff) + 1))
        } else {
            Ok(uval)
        }
    }

    /// UI32 little-endian (Java `readUI32`).
    pub fn read_ui32(&mut self) -> Result<i64, EndOfStreamException> {
        let value = i64::from(self.read_byte()?)
            + (i64::from(self.read_byte()?) << 8)
            + (i64::from(self.read_byte()?) << 16)
            + (i64::from(self.read_byte()?) << 24);
        Ok(value & 0xffff_ffff)
    }

    /// Variable-width UI30 (Java `readUI30`:
    /// low 2 bits of the first byte give the
    /// extra-byte count).
    pub fn read_ui30(&mut self) -> Result<i64, EndOfStreamException> {
        let first = i64::from(self.read_byte()?);
        let mut value = first >> 2;
        match first & 3 {
            0 => {}
            1 => {
                value |= i64::from(self.read_byte()?) << 6;
            }
            2 => {
                value |= i64::from(self.read_byte()?) << 6;
                value |= i64::from(self.read_byte()?) << 14;
            }
            _ => {
                value |= i64::from(self.read_byte()?) << 6;
                value |= i64::from(self.read_byte()?) << 14;
                value |= i64::from(self.read_byte()?) << 22;
            }
        }
        Ok(value)
    }

    /// IEEE float from UI32 bits (Java
    /// `readFLOAT`).
    pub fn read_float(&mut self) -> Result<f32, EndOfStreamException> {
        let bits = u32::try_from(self.read_ui32()?).unwrap_or(0);
        Ok(f32::from_bits(bits))
    }

    /// SI8 (Java `readSI8Internal`).
    fn read_si8_internal(&mut self) -> Result<i32, EndOfStreamException> {
        let uval = i32::from(self.read_byte()?);
        if uval >= 0x80 {
            Ok(-(((!uval) & 0xff) + 1))
        } else {
            Ok(uval)
        }
    }

    /// SI8 (Java `readSI8`).
    pub fn read_si8(&mut self) -> Result<i32, EndOfStreamException> {
        self.read_si8_internal()
    }

    /// SI15 variable-width (Java `readSI15`).
    pub fn read_si15(&mut self) -> Result<i32, EndOfStreamException> {
        let t = self.read_si8_internal()?;
        if t & 1 == 0 {
            Ok(t >> 1)
        } else {
            let head = (t >> 1) & 0x7f;
            Ok(head | (self.read_si8_internal()? << 7))
        }
    }

    /// UI15 variable-width (Java `readUI15`).
    pub fn read_ui15(&mut self) -> Result<i32, EndOfStreamException> {
        let t = i32::from(self.read_byte()?);
        if t & 1 == 0 {
            Ok(t >> 1)
        } else {
            Ok((t >> 1) | (i32::from(self.read_byte()?) << 7))
        }
    }

    /// NUL-terminated string (Java `readString`
    /// via `Utf8Helper.decode`, SWFInputStream.java:660).
    pub fn read_string(&mut self) -> Result<String, EndOfStreamException> {
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let byte = self.read_byte()?;
            if byte == 0 {
                break;
            }
            bytes.push(byte);
        }
        Ok(utf8_decode(&bytes))
    }
}
