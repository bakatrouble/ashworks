// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `BinDataOutputStream.java`
//! (`flash/xfl/BinDataOutputStream.java:22-85`):
//! little-endian scalar writes over a byte
//! buffer (Java wraps an `OutputStream`; the
//! port writes to a `Vec<u8>`).

/// Bin-data output stream (Java
/// `BinDataOutputStream`).
#[derive(Debug, Clone, Default)]
pub struct BinDataOutputStream {
    buffer: Vec<u8>,
}

impl BinDataOutputStream {
    /// Fresh stream (Java `(OutputStream)`
    /// ctor over an empty inner buffer).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Wrap an existing buffer (Java shares
    /// the underlying stream).
    #[must_use]
    pub fn with_buffer(buffer: Vec<u8>) -> Self {
        Self { buffer }
    }

    /// Written bytes (Java delegates to the
    /// wrapped stream).
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.buffer
    }

    /// Written bytes by reference.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Write one byte (Java `write(int)`).
    pub fn write_byte(&mut self, value: u8) {
        self.buffer.push(value);
    }

    /// Write several bytes (Java
    /// `write(int...)`).
    pub fn write_bytes(&mut self, values: &[u8]) {
        self.buffer.extend_from_slice(values);
    }

    /// Write a byte slice (Java
    /// `write(byte[])`).
    pub fn write_slice(&mut self, values: &[u8]) {
        self.buffer.extend_from_slice(values);
    }

    /// Write a slice range (Java
    /// `write(byte[], off, len)`).
    pub fn write_range(&mut self, values: &[u8], offset: usize, len: usize) {
        let end = offset.saturating_add(len).min(values.len());
        let start = offset.min(end);
        self.buffer.extend_from_slice(&values[start..end]);
    }

    /// Write UI16 little-endian (Java
    /// `writeUI16`, `BinDataOutputStream.java:52-55`:
    /// low two bytes of the Java int).
    pub fn write_ui16(&mut self, value: i32) {
        self.buffer.extend_from_slice(&value.to_le_bytes()[..2]);
    }

    /// Write UI32 little-endian (Java
    /// `writeUI32`, `BinDataOutputStream.java:57-62`:
    /// low four bytes of the Java long).
    pub fn write_ui32(&mut self, value: i64) {
        self.buffer.extend_from_slice(&value.to_le_bytes()[..4]);
    }

    /// Write UI64 little-endian (Java
    /// `writeUI64`, `BinDataOutputStream.java:64-73`).
    pub fn write_ui64(&mut self, value: i64) {
        self.buffer.extend_from_slice(&value.to_le_bytes());
    }

    /// Write f32 bits (Java `writeFloat`,
    /// `BinDataOutputStream.java:75-77`).
    pub fn write_float(&mut self, value: f32) {
        self.buffer
            .extend_from_slice(&value.to_bits().to_le_bytes());
    }

    /// Write f64 bits (Java `writeDouble`,
    /// `BinDataOutputStream.java:79-81`).
    pub fn write_double(&mut self, value: f64) {
        self.buffer
            .extend_from_slice(&value.to_bits().to_le_bytes());
    }
}
