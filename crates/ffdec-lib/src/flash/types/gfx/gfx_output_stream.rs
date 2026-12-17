// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.gfx.GFxOutputStream`
//! (Java `OutputStream` wrapper; the port wraps
//! `SwfOutputStream` directly, which is what every
//! Java call site passes). Byte/int writers mask
//! like upstream (no range checks); SI15/UI15/UI30
//! variable-length forms ported as written.

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};

/// GFx output stream (Java `GFxOutputStream`).
pub struct GfxOutputStream<'a> {
    /// Underlying SWF stream (Java `os`).
    sos: &'a mut SwfOutputStream,
    /// Bytes written through this wrapper (Java
    /// `pos`; nested wrappers recount like Java).
    pos: i64,
}

/// Max UInt6 (Java `MaxUInt6`).
pub const MAX_UINT6: i32 = (1 << 6) - 1;
/// Max UInt7 (Java `MaxUInt7`).
pub const MAX_UINT7: i32 = (1 << 7) - 1;
/// Max UInt14 (Java `MaxUInt14`).
pub const MAX_UINT14: i32 = (1 << 14) - 1;
/// Max UInt22 (Java `MaxUInt22`).
pub const MAX_UINT22: i32 = (1 << 22) - 1;
/// Max UInt30 (Java `MaxUInt30`).
pub const MAX_UINT30: i32 = (1 << 30) - 1;
/// Min SInt5 (Java `MinSInt5`).
pub const MIN_SINT5: i32 = -(1 << 4);
/// Max SInt5 (Java `MaxSInt5`).
pub const MAX_SINT5: i32 = (1 << 4) - 1;
/// Min SInt6 (Java `MinSInt6`).
pub const MIN_SINT6: i32 = -(1 << 5);
/// Max SInt6 (Java `MaxSInt6`).
pub const MAX_SINT6: i32 = (1 << 5) - 1;
/// Min SInt7 (Java `MinSInt7`).
pub const MIN_SINT7: i32 = -(1 << 6);
/// Max SInt7 (Java `MaxSInt7`).
pub const MAX_SINT7: i32 = (1 << 6) - 1;
/// Min SInt8 (Java `MinSInt8`).
pub const MIN_SINT8: i32 = -(1 << 7);
/// Max SInt8 (Java `MaxSInt8`).
pub const MAX_SINT8: i32 = (1 << 7) - 1;
/// Min SInt9 (Java `MinSInt9`).
pub const MIN_SINT9: i32 = -(1 << 8);
/// Max SInt9 (Java `MaxSInt9`).
pub const MAX_SINT9: i32 = (1 << 8) - 1;
/// Min SInt10 (Java `MinSInt10`).
pub const MIN_SINT10: i32 = -(1 << 9);
/// Max SInt10 (Java `MaxSInt10`).
pub const MAX_SINT10: i32 = (1 << 9) - 1;
/// Min SInt11 (Java `MinSInt11`).
pub const MIN_SINT11: i32 = -(1 << 10);
/// Max SInt11 (Java `MaxSInt11`).
pub const MAX_SINT11: i32 = (1 << 10) - 1;
/// Min SInt12 (Java `MinSInt12`).
pub const MIN_SINT12: i32 = -(1 << 11);
/// Max SInt12 (Java `MaxSInt12`).
pub const MAX_SINT12: i32 = (1 << 11) - 1;
/// Min SInt13 (Java `MinSInt13`).
pub const MIN_SINT13: i32 = -(1 << 12);
/// Max SInt13 (Java `MaxSInt13`).
pub const MAX_SINT13: i32 = (1 << 12) - 1;
/// Min SInt14 (Java `MinSInt14`).
pub const MIN_SINT14: i32 = -(1 << 13);
/// Max SInt14 (Java `MaxSInt14`).
pub const MAX_SINT14: i32 = (1 << 13) - 1;
/// Min SInt15 (Java `MinSInt15`).
pub const MIN_SINT15: i32 = -(1 << 14);
/// Max SInt15 (Java `MaxSInt15`).
pub const MAX_SINT15: i32 = (1 << 14) - 1;
/// Min SInt17 (Java `MinSInt17`).
pub const MIN_SINT17: i32 = -(1 << 16);
/// Max SInt17 (Java `MaxSInt17`).
pub const MAX_SINT17: i32 = (1 << 16) - 1;
/// Min SInt18 (Java `MinSInt18`).
pub const MIN_SINT18: i32 = -(1 << 17);
/// Max SInt18 (Java `MaxSInt18`).
pub const MAX_SINT18: i32 = (1 << 17) - 1;
/// Min SInt19 (Java `MinSInt19`).
pub const MIN_SINT19: i32 = -(1 << 18);
/// Max SInt19 (Java `MaxSInt19`).
pub const MAX_SINT19: i32 = (1 << 18) - 1;
/// Min SInt20 (Java `MinSInt20`).
pub const MIN_SINT20: i32 = -(1 << 19);
/// Max SInt20 (Java `MaxSInt20`).
pub const MAX_SINT20: i32 = (1 << 19) - 1;
/// Min SInt22 (Java `MinSInt22`).
pub const MIN_SINT22: i32 = -(1 << 21);
/// Max SInt22 (Java `MaxSInt22`).
pub const MAX_SINT22: i32 = (1 << 21) - 1;

impl<'a> GfxOutputStream<'a> {
    /// Wraps a stream (Java constructor).
    pub fn new(sos: &'a mut SwfOutputStream) -> Self {
        Self { sos, pos: 0 }
    }

    /// Bytes written through this wrapper (Java
    /// `getPos`).
    #[must_use]
    pub const fn get_pos(&self) -> i64 {
        self.pos
    }

    /// Underlying stream (Java `os` field access
    /// in nested-wrapper call sites).
    pub fn get_mut(&mut self) -> &mut SwfOutputStream {
        self.sos
    }

    /// Writes one byte (Java `write(int)`).
    pub fn write(&mut self, byte: i32) {
        self.sos.write(byte);
        self.pos += 1;
    }

    /// Writes bytes (Java `write(byte[])`).
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.sos.write_bytes(bytes);
        self.pos += i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    }

    /// Writes UI8 masked (Java `writeUI8`).
    pub fn write_ui8(&mut self, value: i32) {
        self.write(value & 0xff);
    }

    /// Writes UI16 little-endian (Java
    /// `writeUI16`).
    pub fn write_ui16(&mut self, value: i32) {
        self.write(value & 0xff);
        self.write((value >> 8) & 0xff);
    }

    /// Writes SI16 (Java `writeSI16` delegates to
    /// UI16).
    pub fn write_si16(&mut self, value: i32) {
        self.write_ui16(value);
    }

    /// Writes SI8 (Java `writeSI8` delegates to
    /// UI8).
    pub fn write_si8(&mut self, value: i32) {
        self.write_ui8(value);
    }

    /// Writes UI32 little-endian (Java
    /// `writeUI32`).
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java (int)(value >> shift & 0xff) byte extraction; masked to a byte"
    )]
    pub fn write_ui32(&mut self, value: i64) {
        self.write((value & 0xff) as i32);
        self.write(((value >> 8) & 0xff) as i32);
        self.write(((value >> 16) & 0xff) as i32);
        self.write(((value >> 24) & 0xff) as i32);
    }

    /// Writes SI32 (Java `writeSI32` delegates to
    /// UI32).
    pub fn write_si32(&mut self, value: i64) {
        self.write_ui32(value);
    }

    /// Writes FLOAT (Java `writeFLOAT`).
    pub fn write_float(&mut self, value: f32) -> SwfOutputResult<()> {
        self.sos.write_float(value)?;
        self.pos += 4;
        Ok(())
    }

    /// Writes SI15 variable form (Java
    /// `writeSI15`).
    pub fn write_si15(&mut self, value: i32) {
        if (MIN_SINT7..=MAX_SINT7).contains(&value) {
            self.write_ui8(value << 1);
            return;
        }
        self.write_ui8((value << 1) | 1);
        self.write_ui8(value >> 7);
    }

    /// Writes UI15 variable form (Java
    /// `writeUI15`).
    pub fn write_ui15(&mut self, value: i32) {
        if value <= MAX_UINT7 {
            self.write_ui8(value << 1);
            return;
        }
        self.write_ui8((value << 1) | 1);
        self.write_ui8(value >> 7);
    }

    /// Writes UI30 variable form (Java
    /// `writeUI30`).
    pub fn write_ui30(&mut self, value: i32) {
        if value <= MAX_UINT6 {
            self.write_ui8(value << 2);
            return;
        }
        if value <= MAX_UINT14 {
            self.write_ui8((value << 2) | 1);
            self.write_ui8(value >> 6);
            return;
        }
        if value <= MAX_UINT22 {
            self.write_ui8((value << 2) | 2);
            self.write_ui8(value >> 6);
            self.write_ui8(value >> 14);
            return;
        }
        self.write_ui8((value << 2) | 3);
        self.write_ui8(value >> 6);
        self.write_ui8(value >> 14);
        self.write_ui8(value >> 22);
    }
}
