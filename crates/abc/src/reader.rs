//! `BytecodeBuffer` port (`macromedia.abc.BytecodeBuffer`).
//!
//! Little-endian cursor over ABC bytes: `u8`, `u16`, variable-length `u30`
//! (LEB128, up to 5 bytes — mirrors Java `readU32`, including the wrapping
//! fifth-byte shift), `f64` bits, raw bytes. The writer mirrors Java
//! `writeU32` exactly: minimal 1–4 bytes for `0 <= v < 2^28`, otherwise the
//! 5-byte form (also used for all negative `i32`, encoding all 32 bits).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "BytecodeBuffer LEB128/u30 fields are bounded by the AVM2 encoding; the writer masks after truncating on purpose"
)]

/// Decode/encode failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// Ran past the end of the buffer.
    #[error("unexpected EOF at {pos} (need {need} bytes)")]
    UnexpectedEof { pos: usize, need: usize },
    /// Structurally invalid data (bad kind byte, …).
    #[error("invalid ABC data: {0}")]
    InvalidData(String),
}

/// Read cursor over borrowed ABC bytes.
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    #[must_use]
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[must_use]
    pub fn pos(&self) -> usize {
        self.pos
    }

    #[must_use]
    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::UnexpectedEof {
            pos: self.pos,
            need: n,
        })?;
        if end > self.buf.len() {
            return Err(Error::UnexpectedEof {
                pos: self.pos,
                need: n,
            });
        }
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    pub fn read_u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Variable-length unsigned int (AVM2 `u30`/`u32`): 7 payload bits per
    /// byte, continuation bit `0x80`, up to 5 bytes. Mirrors Java `readU32`
    /// (fifth byte shifted by 28 with wrapping, unmasked).
    pub fn read_u30(&mut self) -> Result<u32, Error> {
        let mut result: u32 = u32::from(self.read_u8()?);
        if result & 0x80 == 0 {
            return Ok(result);
        }
        result = (result & 0x7f) | (u32::from(self.read_u8()?) << 7);
        if result & 0x4000 == 0 {
            return Ok(result);
        }
        result = (result & 0x3fff) | (u32::from(self.read_u8()?) << 14);
        if result & 0x20_0000 == 0 {
            return Ok(result);
        }
        result = (result & 0x1f_ffff) | (u32::from(self.read_u8()?) << 21);
        if result & 0x1000_0000 == 0 {
            return Ok(result);
        }
        let fifth = u32::from(self.read_u8()?);
        Ok((result & 0x0fff_ffff) | fifth.wrapping_shl(28))
    }

    /// Signed pool int: same bits as `u30`, reinterpreted (negative values
    /// arrive in the 5-byte form). Mirrors Java `ConstantPool.getInt`.
    pub fn read_int(&mut self) -> Result<i32, Error> {
        Ok(self.read_u30()?.cast_signed())
    }

    /// Little-endian IEEE-754 bits. Stored as `u64` so NaN payloads survive
    /// a decode→encode round-trip bit-exactly (mirrors Java `readDouble`).
    pub fn read_double_bits(&mut self) -> Result<u64, Error> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// Three-byte little-endian signed value (AVM2 `s24`: branch offsets
    /// and `lookupswitch` cases). Sign-extended to `i32`.
    pub fn read_s24(&mut self) -> Result<i32, Error> {
        let b = self.take(3)?;
        let raw = i32::from(b[0]) | (i32::from(b[1]) << 8) | (i32::from(b[2]) << 16);
        Ok((raw << 8) >> 8)
    }

    /// Move the cursor to an absolute position. `mark`/`seek` pairs let a
    /// caller rewind after a speculative decode (`BytecodeBuffer` parity).
    pub fn seek(&mut self, pos: usize) -> Result<(), Error> {
        if pos > self.buf.len() {
            return Err(Error::UnexpectedEof {
                pos: self.pos,
                need: pos.saturating_sub(self.pos),
            });
        }
        self.pos = pos;
        Ok(())
    }

    /// Current position, for a later [`Reader::seek`] (same as [`Reader::pos`],
    /// named for the save/restore use).
    #[must_use]
    pub fn mark(&self) -> usize {
        self.pos
    }

    /// Encoded length of a `u30` value, mirroring [`Writer::write_u30`]
    /// (1–4 bytes up to `2^28`, then the 5-byte form).
    #[must_use]
    pub fn u30_len(v: u32) -> usize {
        if v < 128 {
            1
        } else if v < 16_384 {
            2
        } else if v < 2_097_152 {
            3
        } else if v < 268_435_456 {
            4
        } else {
            5
        }
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], Error> {
        self.take(n)
    }

    /// Owned copy of the next `n` bytes, cursor advanced by `n`
    /// (mirrors Java `readBytes`, `BytecodeBuffer.java:284`). For
    /// callers that retain the bytes beyond the input slice.
    pub fn read_bytes_owned(&mut self, n: usize) -> Result<Vec<u8>, Error> {
        Ok(self.take(n)?.to_vec())
    }

    pub fn skip(&mut self, n: usize) -> Result<(), Error> {
        self.take(n).map(|_| ())
    }

    /// Skip `n` variable-length entries (mirrors `skipEntries`).
    pub fn skip_entries(&mut self, n: u32) -> Result<(), Error> {
        for _ in 0..n {
            self.read_u30()?;
        }
        Ok(())
    }
}

/// Growable little-endian writer. Mirrors Java `writeU8`/`writeU16`/
/// `writeU32`/`writeDouble`.
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    #[must_use]
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    #[must_use]
    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    /// Bytes written so far (mirrors Java `size()`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// The written bytes (mirrors the Java backing array up to `size()`).
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    /// Overwrite the byte at `pos` in place (mirrors Java
    /// `writeU8(pos, v)`, `BytecodeBuffer.java:105` — no resize, length
    /// unchanged; `Encoder.setOpcodeAt`, `Encoder.java:840`). Bounds:
    /// Java indexes its backing array and throws
    /// `ArrayIndexOutOfBoundsException` past the end; here `Vec`
    /// indexing panics. (Java's bound is spare capacity, which this
    /// `Vec`-backed writer does not expose.)
    ///
    /// # Panics
    ///
    /// Panics when `pos >= len()` (see above).
    pub fn write_u8_at(&mut self, pos: usize, v: u8) {
        self.buf[pos] = v;
    }

    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// Minimal LEB128 for `v < 2^28`, else the 5-byte form with the top 4
    /// bits in the last byte (mirrors Java `writeU32`).
    pub fn write_u30(&mut self, v: u32) {
        if v < 128 {
            self.buf.push(v as u8);
        } else if v < 16_384 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 7) as u8 & 0x7f);
        } else if v < 2_097_152 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 14) as u8 & 0x7f);
        } else if v < 268_435_456 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 14) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 21) as u8 & 0x7f);
        } else {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 14) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 21) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 28) as u8 & 0x0f);
        }
    }

    /// Three-byte little-endian signed value (AVM2 `s24`): the low 24 bits,
    /// no range check (FFDec `writeS24`).
    pub fn write_s24(&mut self, v: i32) {
        let u = v.cast_unsigned() & 0x00ff_ffff;
        self.buf.push((u & 0xff) as u8);
        self.buf.push(((u >> 8) & 0xff) as u8);
        self.buf.push(((u >> 16) & 0xff) as u8);
    }

    /// Overwrite the 3-byte field at `pos` in place with the low 24
    /// bits of `v` (mirrors Java `writeS24(pos, v)`,
    /// `BytecodeBuffer.java:122`; `BytecodeBuffer2.updateOffset`,
    /// `Encoder.java:3033` and `:3059`). Bounds as in
    /// [`Writer::write_u8_at`].
    ///
    /// # Panics
    ///
    /// Panics when `pos + 2 >= len()`.
    pub fn write_s24_at(&mut self, pos: usize, v: i32) {
        let u = v.cast_unsigned() & 0x00ff_ffff;
        self.buf[pos] = (u & 0xff) as u8;
        self.buf[pos + 1] = ((u >> 8) & 0xff) as u8;
        self.buf[pos + 2] = ((u >> 16) & 0xff) as u8;
    }

    /// Mirrors Java `writeU32((long) intValue)`: non-negative values use the
    /// minimal form, negatives always take the 5-byte form (all 32 bits).
    pub fn write_int(&mut self, v: i32) {
        self.write_u30(v.cast_unsigned());
    }

    pub fn write_double_bits(&mut self, bits: u64) {
        self.buf.extend_from_slice(&bits.to_le_bytes());
    }

    pub fn write_bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    /// Append `src[start..end]` (inclusive start, exclusive end;
    /// mirrors Java `writeBytes(b, start, end)`,
    /// `BytecodeBuffer.java:195` — `Encoder.endOpcodes`/
    /// `endExceptions`, `Encoder.java:567`/`:602`, and
    /// `ByteArrayPool.writeTo`, `BytecodeBuffer.java:452`). When
    /// `end <= start` the Java loop appends nothing; indexing past
    /// `src` otherwise panics like Java's array access.
    ///
    /// # Panics
    ///
    /// Panics when `start < end` and `end > src.len()`.
    ///
    /// Note: cannot append a range of `self` (the immutable borrow
    /// of `src` conflicts); copy the source slice first if needed.
    /// No Java caller in this port appends a buffer into itself.
    pub fn write_bytes_range(&mut self, src: &[u8], start: usize, end: usize) {
        if start < end {
            self.buf.extend_from_slice(&src[start..end]);
        }
    }
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}
