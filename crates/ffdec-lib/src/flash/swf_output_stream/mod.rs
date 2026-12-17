// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.SWFOutputStream`:
//! byte sink with bit writing and the primitive
//! SWF type writers. Bit writers live in `bits`,
//! RECT/MATRIX/CXFORM writers in `rect_matrix`,
//! filter/button writers in `filters_buttons`, and
//! style/shape/text/sound writers in `styles` and
//! `records`.
//!
//! Documented deviations:
//! - The Java `OutputStream` wraps a `Vec<u8>` sink
//!   (every port call site serializes to memory);
//!   `finish` mirrors try-with-resources `close()`
//!   (bit-align flush, `SWFOutputStream.java:546-552`).
//! - Charset is always UTF-8 (same stance as
//!   `SwfInputStream`); the stored name is kept for
//!   the version-gated `checkCharset` path.
//! - `Configuration._debugCopy` bit-count enlargement
//!   branches are omitted (shipped default is false;
//!   same stance as prior slices).
//! - `writeAmf3Object` lives with the PlaceObject4
//!   writer (AMF3 stream port is a sibling slice);
//!   the raw-trailing-bytes path writes stored bytes.

pub mod bits;
pub mod filters_buttons;
pub mod records;
pub mod rect_matrix;
pub mod shape_writers;
pub mod styles;

use std::fmt;

use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::value_too_large_exception::ValueTooLargeException;

/// Write failure (Java `IOException` from write
/// methods, plus `ValueTooLargeException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwfOutputException {
    /// Value exceeded the target type (Java
    /// `ValueTooLargeException`, unchecked upstream).
    ValueTooLarge(ValueTooLargeException),
    /// I/O-style failure message (Java
    /// `IOException` message).
    Message(String),
}

impl fmt::Display for SwfOutputException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ValueTooLarge(ex) => write!(f, "{ex}"),
            Self::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for SwfOutputException {}

impl From<ValueTooLargeException> for SwfOutputException {
    fn from(ex: ValueTooLargeException) -> Self {
        Self::ValueTooLarge(ex)
    }
}

/// SWF output stream (Java `SWFOutputStream` core).
#[derive(Debug, Clone)]
pub struct SwfOutputStream {
    /// Sink bytes (Java `os`).
    out: Vec<u8>,
    /// SWF version (Java `version`).
    version: i32,
    /// Bytes written (Java `pos`).
    pos: i64,
    /// Start offset in the uncompressed SWF, or -1
    /// (Java `absoluteOffset`).
    absolute_offset: i64,
    /// Bit position 0..8 (Java `bitPos`).
    bit_pos: i32,
    /// Temporary bit byte (Java `tempByte`).
    temp_byte: i32,
    /// Charset name (Java `charset`; UTF-8 only).
    charset: String,
}

/// Result of a write operation.
pub type SwfOutputResult<T> = Result<T, SwfOutputException>;

impl SwfOutputStream {
    /// Constructs a stream (Java
    /// `(os, version, charset)` constructor;
    /// `os` ports as an in-memory sink).
    #[must_use]
    pub fn new(version: i32, charset: &str) -> Self {
        Self::with_absolute_offset(version, charset, -1)
    }

    /// Constructs a stream with a known position in
    /// an uncompressed SWF (Java 4-arg constructor).
    #[must_use]
    pub fn with_absolute_offset(version: i32, charset: &str, absolute_offset: i64) -> Self {
        Self {
            out: Vec::new(),
            version,
            pos: 0,
            absolute_offset,
            bit_pos: 0,
            temp_byte: 0,
            charset: charset.to_string(),
        }
    }

    /// SWF version (Java `version` field read by
    /// writers such as CLIPEVENTFLAGS/CLIPACTIONS).
    #[must_use]
    pub const fn get_version(&self) -> i32 {
        self.version
    }

    /// Charset name (Java `charset` field).
    #[must_use]
    pub fn get_charset(&self) -> &str {
        &self.charset
    }

    /// Current position in the stream (Java
    /// `getPos`, line 145).
    #[must_use]
    pub const fn get_pos(&self) -> i64 {
        self.pos
    }

    /// Position in the uncompressed SWF, or -1 when
    /// no file position is available (Java
    /// `getAbsolutePos`, line 154).
    #[must_use]
    pub const fn get_absolute_pos(&self) -> i64 {
        if self.absolute_offset < 0 {
            -1
        } else {
            self.absolute_offset + self.pos
        }
    }

    /// Flushes pending bits (Java `flush`,
    /// line 546).
    pub fn flush(&mut self) {
        self.align_byte();
    }

    /// Finishes the stream and returns the bytes
    /// (Java try-with-resources `close`).
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        self.align_byte();
        self.out
    }

    /// Aligns to a byte boundary (Java private
    /// `alignByte`, line 239).
    pub fn align_byte(&mut self) {
        if self.bit_pos > 0 {
            self.bit_pos = 0;
            let byte = self.temp_byte;
            self.temp_byte = 0;
            self.write_byte_raw(byte);
        }
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java OutputStream.write(int) emits the low byte; range-checked by callers"
    )]
    fn write_byte_raw(&mut self, byte: i32) {
        self.out.push(byte as u8);
        self.pos += 1;
    }

    /// Writes one byte, aligning first (Java
    /// `write(int)`, line 186).
    pub fn write(&mut self, byte: i32) {
        self.align_byte();
        self.write_byte_raw(byte);
    }

    /// Writes bytes, aligning first (Java
    /// `write(byte[])`, line 199).
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.align_byte();
        self.out.extend_from_slice(bytes);
        self.pos += i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    }

    /// Writes a byte range, aligning first (Java
    /// `write(ByteArrayRange)`, line 226).
    pub fn write_range(&mut self, range: &ByteArrayRange) {
        let start = usize::try_from(range.get_pos()).unwrap_or(0);
        let end = start + usize::try_from(range.get_length()).unwrap_or(0);
        let bytes: Vec<u8> = range.get_array()[start..end].to_vec();
        self.write_bytes(&bytes);
    }

    /// Writes UI8 (Java `writeUI8`, line 251).
    pub fn write_ui8(&mut self, value: i32) -> SwfOutputResult<()> {
        if value > 0xff {
            return Err(ValueTooLargeException::new("UI8", i64::from(value)).into());
        }
        self.write(value);
        Ok(())
    }

    /// Writes a null-terminated string (Java
    /// `writeString`, line 265; embedded-NUL check
    /// ported).
    pub fn write_string(&mut self, value: &str) -> SwfOutputResult<()> {
        let data = value.as_bytes();
        if data.contains(&0) {
            return Err(SwfOutputException::Message(
                "String should not contain null character.".to_string(),
            ));
        }
        self.write_bytes(data);
        self.write(0);
        Ok(())
    }

    /// Writes a netstring (length-prefixed string,
    /// Java `writeNetString`, line 288).
    pub fn write_net_string(&mut self, value: &str) -> SwfOutputResult<()> {
        let data = value.as_bytes();
        self.write_ui8(i32::try_from(data.len()).unwrap_or(i32::MAX))?;
        self.write_bytes(data);
        Ok(())
    }

    /// Writes UI32 (Java `writeUI32`, line 300).
    pub fn write_ui32(&mut self, value: i64) -> SwfOutputResult<()> {
        if value > 0xffff_ffff {
            return Err(ValueTooLargeException::new("UI32", value).into());
        }
        self.write((value & 0xff) as i32);
        self.write(((value >> 8) & 0xff) as i32);
        self.write(((value >> 16) & 0xff) as i32);
        self.write(((value >> 24) & 0xff) as i32);
        Ok(())
    }

    /// Writes UI16 (Java `writeUI16`, line 317).
    pub fn write_ui16(&mut self, value: i32) -> SwfOutputResult<()> {
        if value > 0xffff {
            return Err(ValueTooLargeException::new("UI16", i64::from(value)).into());
        }
        self.write(value & 0xff);
        self.write((value >> 8) & 0xff);
        Ok(())
    }

    /// Writes SI32 (Java `writeSI32`, line 332).
    pub fn write_si32(&mut self, value: i64) -> SwfOutputResult<()> {
        if value > 0x7fff_ffff {
            return Err(ValueTooLargeException::new("SI32", value).into());
        }
        self.write_ui32(value)
    }

    /// Writes SI16 (Java `writeSI16`, line 346).
    pub fn write_si16(&mut self, value: i32) -> SwfOutputResult<()> {
        if value > 0x7fff {
            return Err(ValueTooLargeException::new("SI16", i64::from(value)).into());
        }
        self.write_ui16(value)
    }

    /// Writes SI8 (Java `writeSI8`, line 361; the
    /// upstream `0x7ff` bound is preserved as
    /// written).
    pub fn write_si8(&mut self, value: i32) -> SwfOutputResult<()> {
        if value > 0x7ff {
            return Err(ValueTooLargeException::new("SI8", i64::from(value)).into());
        }
        self.write_ui8(value)
    }

    /// Writes FIXED 16.16 (Java `writeFIXED`,
    /// line 375).
    pub fn write_fixed(&mut self, value: f64) -> SwfOutputResult<()> {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (long)(value * 65536) then SI32 range check; cast truncates like Java"
        )]
        let value_long = (value * f64::from(1 << 16)) as i64;
        self.write_si32(value_long)
    }

    /// Writes FIXED8 8.8 (Java `writeFIXED8`,
    /// line 386).
    pub fn write_fixed8(&mut self, value: f32) -> SwfOutputResult<()> {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int)(value * 256); cast truncates like Java"
        )]
        let value_int = (value * 256.0) as i32;
        self.write_si16(value_int)
    }

    /// Writes UFIXED8 8.8 (Java `writeUFIXED8`,
    /// line 397).
    pub fn write_ufixed8(&mut self, value: f32) -> SwfOutputResult<()> {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int)(value * 256); cast truncates like Java"
        )]
        let value_int = (value * 256.0) as i32;
        self.write_ui16(value_int)
    }

    fn write_long(&mut self, value: i64) {
        // Java writeLong (line 408): buffer[0..4] hold
        // the high 32 bits little-endian, buffer[4..8]
        // the low 32 bits little-endian (preserved as
        // written upstream).
        let mut bytes = [0u8; 8];
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java writeLong casts each 32-bit half to a byte; halves are exact"
        )]
        let hi = (value >> 32) as u32;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java writeLong casts each 32-bit half to a byte; halves are exact"
        )]
        let lo = value as u32;
        bytes[0..4].copy_from_slice(&hi.to_le_bytes());
        bytes[4..8].copy_from_slice(&lo.to_le_bytes());
        self.write_bytes(&bytes);
    }

    /// Writes DOUBLE (Java `writeDOUBLE`, line 428).
    pub fn write_double(&mut self, value: f64) {
        self.write_long(value.to_bits().cast_signed());
    }

    /// Writes FLOAT (Java `writeFLOAT`, line 438).
    pub fn write_float(&mut self, value: f32) -> SwfOutputResult<()> {
        self.write_ui32(i64::from(value.to_bits()))
    }

    /// Writes FLOAT16 (Java `writeFLOAT16`,
    /// line 448).
    pub fn write_float16(&mut self, value: f32) -> SwfOutputResult<()> {
        self.write_ui16(Self::float_to_raw_int16_bits(value))
    }

    /// Float to raw half bits (Java static
    /// `floatToRawInt16Bits`, line 457).
    #[must_use]
    #[allow(
        clippy::cast_possible_wrap,
        reason = "Java int bit assembly; wrapped halves are the format"
    )]
    pub fn float_to_raw_int16_bits(value: f32) -> i32 {
        let bits = value.to_bits();
        let sign = ((bits >> 16) & 0x8000) as i32;
        let exponent = ((bits >> 23) & 0xff) as i32;
        let mut mantissa = (bits & 0x7f_ffff) as i32;
        if exponent == 0xff {
            if mantissa == 0 {
                sign | 0x7c00
            } else {
                let half_mantissa = mantissa >> 13;
                sign | 0x7c00 | if half_mantissa == 0 { 1 } else { half_mantissa }
            }
        } else {
            let mut half_exponent = exponent - 127 + 15;
            if half_exponent >= 0x1f {
                sign | 0x7c00
            } else if half_exponent <= 0 {
                if half_exponent < -10 {
                    sign
                } else {
                    mantissa |= 0x0080_0000;
                    let shift = 14 - half_exponent;
                    let mut half_mantissa = mantissa >> shift;
                    let remainder = mantissa & ((1 << shift) - 1);
                    let halfway = 1 << (shift - 1);
                    if remainder > halfway || (remainder == halfway && (half_mantissa & 1) != 0) {
                        half_mantissa += 1;
                    }
                    sign | half_mantissa
                }
            } else {
                let mut half_mantissa = mantissa >> 13;
                let remainder = mantissa & 0x1fff;
                if remainder > 0x1000 || (remainder == 0x1000 && (half_mantissa & 1) != 0) {
                    half_mantissa += 1;
                    if half_mantissa == 0x400 {
                        half_mantissa = 0;
                        half_exponent += 1;
                        if half_exponent == 0x1f {
                            return sign | 0x7c00;
                        }
                    }
                }
                sign | (half_exponent << 10) | half_mantissa
            }
        }
    }

    /// Writes EncodedU32 (Java `writeEncodedU32`,
    /// line 514).
    pub fn write_encoded_u32(&mut self, value: i64) {
        let mut value = value & 0xffff_ffff;
        loop {
            let mut ret = (value & 0x7f) as i32;
            let last = value < 0x80;
            if value > 0x7f {
                ret += 0x80;
            }
            self.write(ret);
            value >>= 7;
            if last {
                break;
            }
        }
    }
}
