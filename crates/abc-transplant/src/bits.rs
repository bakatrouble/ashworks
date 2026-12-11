// SPDX-License-Identifier: LGPL-3.0-or-later
//! Byte-aligned SWF writer backend.
//!
//! Vendored from ruffle-rs/ruffle `swf/src/write.rs` (`BitWriter`) at
//! upstream commit e5f3ecf (Ruffle is MIT/Apache-2.0 licensed).
//! Only the byte-aligned surface the codec needs is kept (`new` plus
//! `write_u8`); the bit-level methods are deleted. Bit routing still goes
//! through bitter.
use bitter::BitWriter as _;
use std::io;

/// Bit-level SWF writer (byte-aligned use only).
pub struct BitWriter<W: io::Write> {
    bits: bitter::BigEndianWriter<W>,
}

impl<W: io::Write> BitWriter<W> {
    #[inline]
    pub fn new(inner: W) -> Self {
        Self {
            bits: bitter::BigEndianWriter::new(inner),
        }
    }

    #[inline]
    pub fn write_u8(&mut self, value: u8) -> io::Result<()> {
        self.bits.write_u8(value)
    }
}
